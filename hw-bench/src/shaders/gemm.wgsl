struct Params {
    n: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> a: array<f32>;
@group(0) @binding(2) var<storage, read> b: array<f32>;
@group(0) @binding(3) var<storage, read_write> c: array<f32>;

const TILE: u32 = 16u;

var<workgroup> tile_a: array<f32, 256>;
var<workgroup> tile_b: array<f32, 256>;

@compute @workgroup_size(16, 16, 1)
fn main(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(global_invocation_id) gid: vec3<u32>,
) {
    let n = params.n;
    let row = gid.y;
    let col = gid.x;
    let lx = lid.x;
    let ly = lid.y;

    var acc: f32 = 0.0;
    let num_tiles = (n + TILE - 1u) / TILE;

    for (var t: u32 = 0u; t < num_tiles; t = t + 1u) {
        let a_col = t * TILE + lx;
        let b_row = t * TILE + ly;

        if (row < n && a_col < n) {
            tile_a[ly * TILE + lx] = a[row * n + a_col];
        } else {
            tile_a[ly * TILE + lx] = 0.0;
        }

        if (b_row < n && col < n) {
            tile_b[ly * TILE + lx] = b[b_row * n + col];
        } else {
            tile_b[ly * TILE + lx] = 0.0;
        }

        workgroupBarrier();

        for (var k: u32 = 0u; k < TILE; k = k + 1u) {
            acc = fma(tile_a[ly * TILE + k], tile_b[k * TILE + lx], acc);
        }

        workgroupBarrier();
    }

    if (row < n && col < n) {
        c[row * n + col] = acc;
    }
}
