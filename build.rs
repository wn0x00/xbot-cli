use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

#[path = "src/studio/guide/resources.rs"]
mod resources;

const DEPLOY_FILES: &[&str] = &[
    "XbotInjectee.dll",
    "XbotInjectee.identity",
    "XbotInjectee.runtimeconfig.json",
    "XbotShim.dll",
];

fn main() {
    println!("cargo:rerun-if-changed=skills");
    let bundles = resources::load(Path::new("skills")).expect("read standalone Skills");
    let output = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(
        output.join("skills.json"),
        serde_json::to_vec(&bundles).unwrap(),
    )
    .unwrap();

    for path in ["payload/injectee", "payload/shim", "payload/deploy"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let payload_hash = verify_payload(Path::new("payload"));
    println!("cargo:rustc-env=XBOT_PAYLOAD_HASH={payload_hash}");
}

fn verify_payload(payload_root: &Path) -> String {
    let source_files = collect_source_files(payload_root);
    let source_sha = hash_entries(payload_root, &source_files);

    let deploy_dir = payload_root.join("deploy");
    let manifest_path = deploy_dir.join("payload.manifest.json");
    let manifest_bytes = fs::read(&manifest_path).unwrap_or_else(|e| {
        panic!(
            "missing {}: {e}; run scripts/build-payload.ps1 to regenerate payload artifacts",
            manifest_path.display()
        )
    });
    let manifest: Value = serde_json::from_slice(&manifest_bytes)
        .expect("payload/deploy/payload.manifest.json must be valid JSON");

    let expected_source = manifest["sourceSha256"]
        .as_str()
        .expect("payload.manifest.json missing sourceSha256");
    if expected_source != source_sha {
        panic!(
            "payload sources changed without rebuilding deploy artifacts (manifest={expected_source}, actual={source_sha}); run scripts/build-payload.ps1"
        );
    }

    let identity_path = deploy_dir.join("XbotInjectee.identity");
    let identity = fs::read_to_string(&identity_path)
        .expect("read payload/deploy/XbotInjectee.identity")
        .trim()
        .to_owned();
    let manifest_identity = manifest["identity"]
        .as_str()
        .expect("payload.manifest.json missing identity");
    if identity != manifest_identity {
        panic!(
            "payload identity mismatch (manifest={manifest_identity}, file={identity}); run scripts/build-payload.ps1"
        );
    }

    let mut combined = Vec::new();
    combined.extend_from_slice(b"source\0");
    combined.extend_from_slice(source_sha.as_bytes());
    combined.push(0);

    for name in DEPLOY_FILES {
        let entry = &manifest["files"][*name];
        let expected_sha = entry["sha256"]
            .as_str()
            .unwrap_or_else(|| panic!("payload.manifest.json missing sha256 for {name}"));
        let expected_bytes = entry["bytes"]
            .as_u64()
            .unwrap_or_else(|| panic!("payload.manifest.json missing bytes for {name}"));
        let path = deploy_dir.join(name);
        let bytes = fs::read(&path)
            .unwrap_or_else(|e| panic!("missing deployed payload file {}: {e}", path.display()));
        let actual_bytes = bytes.len() as u64;
        let actual_sha = sha256_hex(&bytes);
        if actual_bytes != expected_bytes || actual_sha != expected_sha {
            panic!(
                "deployed payload file {name} does not match manifest (expected {expected_bytes}B/{expected_sha}, actual {actual_bytes}B/{actual_sha}); run scripts/build-payload.ps1"
            );
        }
        combined.extend_from_slice(name.as_bytes());
        combined.push(0);
        combined.extend_from_slice(actual_bytes.to_string().as_bytes());
        combined.push(0);
        combined.extend_from_slice(actual_sha.as_bytes());
        combined.push(0);
    }

    sha256_hex(&combined)[..16].to_owned()
}

fn collect_source_files(payload_root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let injectee_src = payload_root.join("injectee").join("src");
    collect_files_matching(
        &injectee_src,
        payload_root,
        &|n| n.ends_with(".cs"),
        &mut files,
    );
    files.push("injectee/XbotInjectee.runtimeconfig.json".to_owned());

    let shim_src = payload_root.join("shim").join("src");
    collect_files_matching(&shim_src, payload_root, &|n| n.ends_with(".rs"), &mut files);
    files.push("shim/Cargo.toml".to_owned());
    files.push("shim/Cargo.lock".to_owned());

    files.sort();
    files
}

fn collect_files_matching(
    dir: &Path,
    base: &Path,
    accept: &dyn Fn(&str) -> bool,
    out: &mut Vec<String>,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files_matching(&path, base, accept, out);
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if accept(name) {
                let rel = path
                    .strip_prefix(base)
                    .expect("path under payload root")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(rel);
            }
        }
    }
}

fn hash_entries(base: &Path, rel_paths: &[String]) -> String {
    let mut buf = Vec::new();
    for rel in rel_paths {
        let full = base.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let bytes = fs::read(&full)
            .unwrap_or_else(|e| panic!("read payload source {}: {e}", full.display()));
        buf.extend_from_slice(rel.as_bytes());
        buf.push(0);
        buf.extend_from_slice(bytes.len().to_string().as_bytes());
        buf.push(0);
        buf.extend_from_slice(&bytes);
        buf.push(0);
    }
    sha256_hex(&buf)
}

// Compact FIPS 180-4 SHA-256 so build.rs needs no extra build dependencies.
const H0: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];
const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (word, chunk) in w.iter_mut().take(16).zip(block.chunks_exact(4)) {
        *word = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (slot, delta) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *slot = slot.wrapping_add(delta);
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let mut state = H0;
    let mut chunks = data.chunks_exact(64);
    for chunk in chunks.by_ref() {
        sha256_compress(&mut state, chunk.try_into().unwrap());
    }
    let rem = chunks.remainder();
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    let total_len = if rem.len() < 56 { 64 } else { 128 };
    let bit_len = (data.len() as u64).wrapping_mul(8);
    tail[total_len - 8..total_len].copy_from_slice(&bit_len.to_be_bytes());
    sha256_compress(&mut state, tail[..64].try_into().unwrap());
    if total_len == 128 {
        sha256_compress(&mut state, tail[64..128].try_into().unwrap());
    }
    state.iter().map(|w| format!("{w:08x}")).collect()
}
