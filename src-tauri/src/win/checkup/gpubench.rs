//! The graphics card load test: a compute shader of fixed floating-point work through Direct3D
//! 11. Every batch must give the same bits as the first one, so a wrong answer means an
//! unstable card. Works on any card Windows has a driver for.

use crate::win::hardware::gpus::luid_key;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{s, Interface, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{ID3DBlob, ID3DInclude, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory1};

const GROUPS: u32 = 4096;
const THREADS: u64 = GROUPS as u64 * 256;
/// Loop turns in the shader, each 8 steps of 4 float4 multiply-adds (2 operations each).
const FLOPS_PER_THREAD: u64 = 128 * 8 * 4 * 4 * 2;

const SHADER: &str = r"
RWStructuredBuffer<float4> Out : register(u0);
#define STEP a = a * m + k; b = b * m + k; c = c * m + k; d = d * m + k;
[numthreads(256, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    float4 a = float4(id.x, id.x + 1, id.x + 2, id.x + 3) * 1e-6;
    float4 b = a + 0.25, c = a + 0.5, d = a + 0.75;
    float4 m = 0.9993 + a * 1e-9, k = 0.0007;
    [loop] for (uint i = 0; i < 128; i++) { STEP STEP STEP STEP STEP STEP STEP STEP }
    Out[id.x] = a + b + c + d;
}";

pub struct GpuRun {
    pub gflops: f64,
    pub errors: u64,
}

struct Bench {
    ctx: ID3D11DeviceContext,
    out: ID3D11Buffer,
    staging: ID3D11Buffer,
}

impl Bench {
    fn open(luid: &str) -> Result<Bench, String> {
        let e = |what: &'static str| move |err: windows::core::Error| format!("{what}: {}", err.message());
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(e("DXGI"))?;
            let adapter = (0..)
                .map_while(|i| factory.EnumAdapters1(i).ok())
                .find(|a| a.GetDesc1().is_ok_and(|d| luid_key(d.AdapterLuid.HighPart, d.AdapterLuid.LowPart) == luid))
                .ok_or("The graphics card was not found.")?;
            let adapter: IDXGIAdapter = adapter.cast().map_err(e("DXGI"))?;
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
            .map_err(e("Direct3D 11"))?;
            let (device, ctx): (ID3D11Device, ID3D11DeviceContext) = (device.ok_or("Direct3D 11")?, ctx.ok_or("Direct3D 11")?);

            let mut blob: Option<ID3DBlob> = None;
            D3DCompile(SHADER.as_ptr() as _, SHADER.len(), PCSTR::null(), None, None::<&ID3DInclude>, s!("main"), s!("cs_5_0"), 0, 0, &mut blob, None)
                .map_err(e("Shader"))?;
            let blob = blob.ok_or("Shader")?;
            let code = std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize());
            let mut shader = None;
            device.CreateComputeShader(code, None, Some(&mut shader)).map_err(e("Shader"))?;

            let size = (THREADS * 16) as u32;
            let mut out = None;
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: size,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_UNORDERED_ACCESS.0 as u32,
                MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
                StructureByteStride: 16,
                CPUAccessFlags: 0,
            };
            device.CreateBuffer(&desc, None, Some(&mut out)).map_err(e("Buffer"))?;
            let out = out.ok_or("Buffer")?;
            let mut staging = None;
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: size,
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            device.CreateBuffer(&desc, None, Some(&mut staging)).map_err(e("Buffer"))?;
            let mut view = None;
            device.CreateUnorderedAccessView(&out, None, Some(&mut view)).map_err(e("Buffer"))?;

            ctx.CSSetShader(shader.as_ref(), None);
            ctx.CSSetUnorderedAccessViews(0, 1, Some(&view), None);
            Ok(Bench { ctx, out, staging: staging.ok_or("Buffer")? })
        }
    }

    /// Runs `n` passes and reads the answer back, which waits for the card to finish.
    fn batch(&self, n: u32) -> Result<Vec<u32>, String> {
        unsafe {
            for _ in 0..n {
                self.ctx.Dispatch(GROUPS, 1, 1);
            }
            self.ctx.CopyResource(&self.staging, &self.out);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut map)).map_err(|e| format!("The graphics card stopped: {}", e.message()))?;
            let bits = std::slice::from_raw_parts(map.pData as *const u32, THREADS as usize * 4).to_vec();
            self.ctx.Unmap(&self.staging, 0);
            Ok(bits)
        }
    }
}

/// Loads the card with the given LUID for `dur`. Batches last about 200 ms so Windows never
/// thinks the card hung, and the answer is checked after each one.
pub fn run(luid: &str, dur: Duration, stop: &AtomicBool) -> Result<GpuRun, String> {
    let bench = Bench::open(luid)?;
    let first = bench.batch(1)?;
    let mut n = 1u32;
    loop {
        let t = Instant::now();
        bench.batch(n)?;
        let took = t.elapsed();
        if took >= Duration::from_millis(100) || n >= 4096 {
            n = ((n as f64 * 0.2 / took.as_secs_f64().max(1e-4)) as u32).clamp(1, 4096);
            break;
        }
        n *= 2;
    }
    let (start, mut passes, mut errors) = (Instant::now(), 0u64, 0u64);
    while start.elapsed() < dur && !stop.load(Ordering::Relaxed) {
        let bits = bench.batch(n)?;
        errors += bits.chunks(4).zip(first.chunks(4)).filter(|(a, b)| a != b).count() as u64;
        passes += n as u64;
    }
    let secs = start.elapsed().as_secs_f64().max(1e-3);
    Ok(GpuRun { gflops: (passes * THREADS * FLOPS_PER_THREAD) as f64 / secs / 1e9, errors })
}
