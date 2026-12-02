//! The Disk space page: what fills a drive or a folder.
//!
//! A scan walks the folders with several threads and keeps every file and folder in one compact
//! arena: a node knows its parent, its name, its size and how many files it holds. Children of a
//! folder are added in one go, so they sit next to each other and a folder only stores where its
//! children start and how many there are. Sizes are summed once at the end, from the last node
//! back to the first, which works because a child always comes after its parent.
//!
//! The page only receives what it shows: one folder's children, a few levels for the treemap,
//! the largest files and the totals by type. What talks to the system (listing a folder, the
//! drives, the Recycle Bin) lives in `plat::diskmap`.
//!
//! TODO: reading the NTFS master file table directly (`\\.\C:` with FSCTL_ENUM_USN_DATA for names
//! and parents, sizes from the MFT records) would make a full drive scan much faster when Akmē
//! runs as administrator. The parallel walk below is the only scanner for now.

// Outside Windows the page does not exist, so most of this is never called there.
#![cfg_attr(not(windows), allow(dead_code))]

pub mod commands;

use serde::Serialize;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// One item of a folder, as the system lists it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    /// Bytes in the file. Zero for folders.
    pub size: u64,
    /// A junction or a symbolic link to a folder: shown, never followed.
    pub link: bool,
}

/// A drive the page offers to scan.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    /// "C:\".
    pub path: String,
    pub label: String,
    /// "NTFS", "exFAT"...
    pub fs: String,
    pub removable: bool,
    pub total: u64,
    pub free: u64,
}

const DIR: u8 = 1;
const DENIED: u8 = 2;
const LINK: u8 = 4;
const GONE: u8 = 8;

#[derive(Debug)]
struct Node {
    name: Box<str>,
    parent: u32,
    /// Where the children start in the arena, and how many there are.
    first: u32,
    count: u32,
    size: u64,
    files: u64,
    flags: u8,
}

/// Every file and folder of one scan.
#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
    root: PathBuf,
}

/// What the page shows for one file or folder.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfo {
    pub id: u32,
    pub name: String,
    pub size: u64,
    pub files: u64,
    pub dir: bool,
    /// A folder with something inside.
    pub has_children: bool,
    /// A folder Akmē was not allowed to open.
    pub denied: bool,
    pub link: bool,
}

/// One folder's children, largest first.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Children {
    pub items: Vec<NodeInfo>,
    /// Children left out because the list is capped, and what they weigh together.
    pub more: u64,
    pub more_bytes: u64,
}

/// A node of the treemap, with a few levels of children.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapNode {
    pub id: u32,
    pub name: String,
    pub size: u64,
    pub dir: bool,
    pub children: Vec<MapNode>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TypeInfo {
    /// Lower case, without the dot. Empty for files without an extension.
    pub ext: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Crumb {
    pub id: u32,
    pub name: String,
}

impl Tree {
    pub fn new(root: PathBuf) -> Tree {
        let name = root.display().to_string();
        Tree { nodes: vec![Node { name: name.into(), parent: 0, first: 0, count: 0, size: 0, files: 0, flags: DIR }], root }
    }

    pub fn root_path(&self) -> &Path {
        &self.root
    }

    /// Adds a folder's content in one block. Gives the id of each subfolder to open next.
    pub fn add_children(&mut self, parent: u32, entries: Vec<Entry>) -> Vec<u32> {
        let first = self.nodes.len() as u32;
        let mut dirs = Vec::new();
        for (i, e) in entries.into_iter().enumerate() {
            let id = first + i as u32;
            let mut flags = 0;
            if e.dir {
                flags |= DIR;
                if e.link {
                    flags |= LINK;
                } else {
                    dirs.push(id);
                }
            }
            let (size, files) = if e.dir { (0, 0) } else { (e.size, 1) };
            self.nodes.push(Node { name: e.name.into(), parent, first: 0, count: 0, size, files, flags });
        }
        let count = self.nodes.len() as u32 - first;
        let p = &mut self.nodes[parent as usize];
        p.first = first;
        p.count = count;
        dirs
    }

    pub fn mark_denied(&mut self, id: u32) {
        self.nodes[id as usize].flags |= DENIED;
    }

    /// Adds every size and file count into the folders above. Call it once, after the walk.
    pub fn finish(&mut self) {
        for id in (1..self.nodes.len()).rev() {
            let (parent, size, files) = {
                let n = &self.nodes[id];
                (n.parent as usize, n.size, n.files)
            };
            let p = &mut self.nodes[parent];
            p.size += size;
            p.files += files;
        }
    }

    pub fn valid(&self, id: u32) -> bool {
        (id as usize) < self.nodes.len() && self.nodes[id as usize].flags & GONE == 0
    }

    pub fn path(&self, id: u32) -> PathBuf {
        let mut names = Vec::new();
        let mut at = id;
        while at != 0 {
            let n = &self.nodes[at as usize];
            names.push(&*n.name);
            at = n.parent;
        }
        let mut p = self.root.clone();
        for name in names.into_iter().rev() {
            p.push(name);
        }
        p
    }

    /// From the root down to `id`.
    pub fn trail(&self, id: u32) -> Vec<Crumb> {
        let mut out = Vec::new();
        let mut at = id;
        loop {
            out.push(Crumb { id: at, name: self.nodes[at as usize].name.to_string() });
            if at == 0 {
                break;
            }
            at = self.nodes[at as usize].parent;
        }
        out.reverse();
        out
    }

    pub fn info(&self, id: u32) -> NodeInfo {
        let n = &self.nodes[id as usize];
        NodeInfo {
            id,
            name: n.name.to_string(),
            size: n.size,
            files: n.files,
            dir: n.flags & DIR != 0,
            has_children: n.count > 0 && self.child_ids(id).next().is_some(),
            denied: n.flags & DENIED != 0,
            link: n.flags & LINK != 0,
        }
    }

    fn child_ids(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let n = &self.nodes[id as usize];
        (n.first..n.first + n.count).filter(|&c| self.nodes[c as usize].flags & GONE == 0)
    }

    /// Children of `id`, largest first, then by name.
    pub fn sorted_children(&self, id: u32) -> Vec<u32> {
        let mut ids: Vec<u32> = self.child_ids(id).collect();
        ids.sort_by(|&a, &b| {
            let (na, nb) = (&self.nodes[a as usize], &self.nodes[b as usize]);
            nb.size.cmp(&na.size).then_with(|| na.name.to_lowercase().cmp(&nb.name.to_lowercase()))
        });
        ids
    }

    pub fn children(&self, id: u32, limit: usize) -> Children {
        let ids = self.sorted_children(id);
        let rest = ids.get(limit..).unwrap_or(&[]);
        Children {
            items: ids.iter().take(limit).map(|&c| self.info(c)).collect(),
            more: rest.len() as u64,
            more_bytes: rest.iter().map(|&c| self.nodes[c as usize].size).sum(),
        }
    }

    /// `id` and its children down to `depth` levels, for the treemap. Items smaller than
    /// `min_bytes` are left out (too small to draw), and at most `per_level` per folder.
    pub fn map(&self, id: u32, depth: u32, per_level: usize, min_bytes: u64) -> MapNode {
        let n = &self.nodes[id as usize];
        let mut children = Vec::new();
        if depth > 0 {
            for c in self.sorted_children(id).into_iter().take(per_level) {
                if self.nodes[c as usize].size < min_bytes.max(1) {
                    break;
                }
                children.push(self.map(c, depth - 1, per_level, min_bytes));
            }
        }
        MapNode { id, name: n.name.to_string(), size: n.size, dir: n.flags & DIR != 0, children }
    }

    fn files(&self) -> impl Iterator<Item = (u32, &Node)> {
        self.nodes.iter().enumerate().filter(|(_, n)| n.flags & (DIR | GONE) == 0).map(|(i, n)| (i as u32, n))
    }

    /// The `n` largest files, largest first.
    pub fn largest(&self, n: usize) -> Vec<FileInfo> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let mut heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::with_capacity(n + 1);
        for (id, node) in self.files() {
            if heap.len() < n {
                heap.push(Reverse((node.size, id)));
            } else if heap.peek().is_some_and(|Reverse((s, _))| node.size > *s) {
                heap.pop();
                heap.push(Reverse((node.size, id)));
            }
        }
        let mut out: Vec<(u64, u32)> = heap.into_iter().map(|Reverse(x)| x).collect();
        out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        out.into_iter()
            .map(|(size, id)| FileInfo {
                id,
                name: self.nodes[id as usize].name.to_string(),
                path: self.path(id).display().to_string(),
                size,
            })
            .collect()
    }

    /// Bytes and files by extension, heaviest first.
    pub fn by_type(&self, n: usize) -> Vec<TypeInfo> {
        let mut map: HashMap<String, (u64, u64)> = HashMap::new();
        for (_, node) in self.files() {
            let e = map.entry(extension(&node.name)).or_default();
            e.0 += node.size;
            e.1 += 1;
        }
        let mut out: Vec<TypeInfo> = map.into_iter().map(|(ext, (bytes, files))| TypeInfo { ext, bytes, files }).collect();
        out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.ext.cmp(&b.ext)));
        out.truncate(n);
        out
    }

    /// The item was sent to the Recycle Bin: it leaves the tree and its folders get lighter.
    pub fn remove(&mut self, id: u32) {
        if id == 0 || !self.valid(id) {
            return;
        }
        let (size, files) = (self.nodes[id as usize].size, self.nodes[id as usize].files);
        self.nodes[id as usize].flags |= GONE;
        let mut at = self.nodes[id as usize].parent;
        loop {
            let p = &mut self.nodes[at as usize];
            p.size -= size;
            p.files -= files;
            if at == 0 {
                break;
            }
            at = p.parent;
        }
    }

    pub fn denied_count(&self) -> u64 {
        self.nodes.iter().filter(|n| n.flags & DENIED != 0).count() as u64
    }

    pub fn folder_count(&self) -> u64 {
        self.nodes.iter().skip(1).filter(|n| n.flags & DIR != 0).count() as u64
    }
}

/// "photo.JPG" gives "jpg". Hidden files like ".gitignore" and odd long tails count as no extension.
pub fn extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 12 && !ext.contains(' ') => ext.to_lowercase(),
        _ => String::new(),
    }
}

/// Counters the page sees while a scan runs.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub folders: AtomicU64,
    pub bytes: AtomicU64,
    pub current: Mutex<String>,
}

#[derive(Default)]
struct Queue {
    jobs: Vec<(u32, PathBuf)>,
    /// Workers listing a folder right now: while one does, more jobs may come.
    active: usize,
}

/// Walks `root` with `threads` workers, `list` reading one folder. None when cancelled.
pub fn walk<F>(root: &Path, threads: usize, list: F, progress: &Progress, cancel: &AtomicBool) -> Option<Tree>
where
    F: Fn(&Path) -> io::Result<Vec<Entry>> + Sync,
{
    let tree = Mutex::new(Tree::new(root.to_path_buf()));
    let queue = Mutex::new(Queue { jobs: vec![(0, root.to_path_buf())], active: 0 });
    let wake = Condvar::new();

    let worker = || loop {
        let (id, path) = {
            let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if cancel.load(Ordering::Relaxed) {
                    wake.notify_all();
                    return;
                }
                if let Some(job) = q.jobs.pop() {
                    q.active += 1;
                    break job;
                }
                if q.active == 0 {
                    wake.notify_all();
                    return;
                }
                q = wake.wait_timeout(q, Duration::from_millis(50)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };

        let listed = list(&path);
        if let Ok(mut cur) = progress.current.try_lock() {
            *cur = path.display().to_string();
        }
        let mut next = Vec::new();
        {
            let mut t = tree.lock().unwrap_or_else(|e| e.into_inner());
            match listed {
                Ok(entries) => {
                    let (mut files, mut bytes) = (0, 0);
                    for e in entries.iter().filter(|e| !e.dir) {
                        files += 1;
                        bytes += e.size;
                    }
                    progress.files.fetch_add(files, Ordering::Relaxed);
                    progress.bytes.fetch_add(bytes, Ordering::Relaxed);
                    for d in t.add_children(id, entries) {
                        next.push((d, path.join(&*t.nodes[d as usize].name)));
                    }
                    progress.folders.fetch_add(next.len() as u64, Ordering::Relaxed);
                }
                Err(_) => t.mark_denied(id),
            }
        }

        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
        q.jobs.extend(next);
        q.active -= 1;
        wake.notify_all();
    };

    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(worker);
        }
    });

    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let mut tree = tree.into_inner().unwrap_or_else(|e| e.into_inner());
    tree.finish();
    Some(tree)
}

/// A portable folder listing with `std::fs`, used outside Windows and in tests.
#[cfg_attr(windows, allow(dead_code))]
pub fn std_list(path: &Path) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for item in std::fs::read_dir(path)? {
        let Ok(item) = item else { continue };
        let Ok(meta) = item.metadata() else { continue };
        let link = meta.file_type().is_symlink();
        let dir = meta.is_dir() || (link && item.path().is_dir());
        out.push(Entry {
            name: item.file_name().to_string_lossy().into_owned(),
            dir,
            size: if dir || link { 0 } else { meta.len() },
            link,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> Entry {
        Entry { name: name.into(), dir: false, size, link: false }
    }
    fn dir(name: &str) -> Entry {
        Entry { name: name.into(), dir: true, size: 0, link: false }
    }

    /// root: a.txt (10), docs/ (b.pdf 100, c.PDF 50, deep/ (d 5)), link/ (a junction)
    fn sample() -> Tree {
        let mut t = Tree::new(PathBuf::from("R:\\"));
        let dirs = t.add_children(0, vec![file("a.txt", 10), dir("docs"), Entry { link: true, ..dir("link") }]);
        assert_eq!(dirs.len(), 1, "a junction is never opened");
        let docs = dirs[0];
        let deep = t.add_children(docs, vec![file("b.pdf", 100), dir("deep"), file("c.PDF", 50)])[0];
        t.add_children(deep, vec![file("d", 5)]);
        t.finish();
        t
    }

    #[test]
    fn sizes_and_counts_add_up() {
        let t = sample();
        let root = t.info(0);
        assert_eq!((root.size, root.files), (165, 4));
        let docs = t.children(0, 10).items[0].clone();
        assert_eq!((docs.name.as_str(), docs.size, docs.files, docs.dir), ("docs", 155, 3, true));
        assert_eq!(t.folder_count(), 3);
    }

    #[test]
    fn children_largest_first_and_capped() {
        let t = sample();
        let c = t.children(0, 2);
        let names: Vec<_> = c.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["docs", "a.txt"]);
        assert_eq!((c.more, c.more_bytes), (1, 0));
        let link = t.children(0, 10).items.into_iter().find(|i| i.name == "link").unwrap();
        assert!(link.link && !link.has_children);
    }

    #[test]
    fn paths_and_trail() {
        let t = sample();
        let docs = t.children(0, 1).items[0].id;
        let deep = t.children(docs, 10).items.into_iter().find(|i| i.name == "deep").unwrap().id;
        let d = t.children(deep, 1).items[0].id;
        assert_eq!(t.path(d), PathBuf::from("R:\\").join("docs").join("deep").join("d"));
        let names: Vec<_> = t.trail(d).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["R:\\", "docs", "deep", "d"]);
    }

    #[test]
    fn largest_and_types() {
        let t = sample();
        let big: Vec<_> = t.largest(2).into_iter().map(|f| (f.name, f.size)).collect();
        assert_eq!(big, [("b.pdf".to_string(), 100), ("c.PDF".to_string(), 50)]);
        let types = t.by_type(10);
        assert_eq!(types[0], TypeInfo { ext: "pdf".into(), bytes: 150, files: 2 });
        assert_eq!(types[1], TypeInfo { ext: "txt".into(), bytes: 10, files: 1 });
        assert_eq!(types[2], TypeInfo { ext: String::new(), bytes: 5, files: 1 });
    }

    #[test]
    fn remove_updates_parents() {
        let mut t = sample();
        let docs = t.children(0, 1).items[0].id;
        let b = t.children(docs, 1).items[0].id;
        t.remove(b);
        assert!(!t.valid(b));
        assert_eq!((t.info(docs).size, t.info(docs).files), (55, 2));
        assert_eq!((t.info(0).size, t.info(0).files), (65, 3));
        assert!(t.largest(10).iter().all(|f| f.id != b));
        t.remove(0);
        assert!(t.valid(0), "the root never goes");
    }

    #[test]
    fn map_prunes_small_items() {
        let t = sample();
        let m = t.map(0, 2, 10, 20);
        let names: Vec<_> = m.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["docs"]);
        let docs: Vec<_> = m.children[0].children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(docs, ["b.pdf", "c.PDF"]);
    }

    #[test]
    fn extensions() {
        assert_eq!(extension("Movie.MKV"), "mkv");
        assert_eq!(extension(".gitignore"), "");
        assert_eq!(extension("README"), "");
        assert_eq!(extension("archive.tar.gz"), "gz");
        assert_eq!(extension("name.with a space"), "");
    }

    #[test]
    fn walk_matches_a_real_folder() {
        let root = std::env::temp_dir().join(format!("akme-diskmap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a").join("b")).unwrap();
        std::fs::create_dir_all(root.join("c")).unwrap();
        std::fs::write(root.join("top.bin"), vec![0u8; 1000]).unwrap();
        std::fs::write(root.join("a").join("x.txt"), vec![0u8; 300]).unwrap();
        std::fs::write(root.join("a").join("b").join("y.txt"), vec![0u8; 20]).unwrap();
        std::fs::write(root.join("c").join("z"), b"").unwrap();

        let progress = Progress::default();
        let cancel = AtomicBool::new(false);
        let t = walk(&root, 4, std_list, &progress, &cancel).expect("not cancelled");
        let _ = std::fs::remove_dir_all(&root);

        let info = t.info(0);
        assert_eq!((info.size, info.files), (1320, 4));
        assert_eq!(t.folder_count(), 3);
        assert_eq!(progress.files.load(Ordering::Relaxed), 4);
        assert_eq!(progress.bytes.load(Ordering::Relaxed), 1320);
        let a = t.children(0, 10).items.into_iter().find(|i| i.name == "a").unwrap();
        assert_eq!((a.size, a.files), (320, 2));

        let stop = AtomicBool::new(true);
        assert!(walk(&std::env::temp_dir(), 2, std_list, &Progress::default(), &stop).is_none());
    }
}
