use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/logo.png");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let ico_path = manifest_dir.join("assets").join("icon.ico");
    if !ico_path.exists() {
        println!("cargo:warning=Missing icon asset at {}; skipping Windows icon embedding", ico_path.display());
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "4.1.0".into());
    let ver_core = version.split(['-', '+']).next().unwrap_or(&version);
    let mut nums: Vec<u16> = ver_core
        .split('.')
        .filter_map(|p| p.parse::<u16>().ok())
        .collect();
    while nums.len() < 4 {
        nums.push(0);
    }
    let ver_commas = format!("{},{},{},{}", nums[0], nums[1], nums[2], nums[3]);
    let assets_dir = manifest_dir.join("assets");

    let rc_contents = format!(
        r#"#pragma code_page(65001)
1 ICON "icon.ico"

1 VERSIONINFO
FILEVERSION {ver_commas}
PRODUCTVERSION {ver_commas}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "c1ya\0"
            VALUE "FileDescription", "RL Swapper\0"
            VALUE "FileVersion", "{ver_str}\0"
            VALUE "InternalName", "RL_Swapper\0"
            VALUE "LegalCopyright", "MIT License (c) c1ya\0"
            VALUE "OriginalFilename", "RL_Swapper.exe\0"
            VALUE "ProductName", "RL Swapper\0"
            VALUE "ProductVersion", "{ver_str}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#,
        ver_commas = ver_commas,
        ver_str = version,
    );

    let rc_path = out_dir.join("app_resource.rc");
    fs::write(&rc_path, rc_contents).expect("write app_resource.rc");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "x86_64".into());

    if target_env == "gnu" {
        let obj_path = out_dir.join("app_resource.o");
        if let Some(windres) = find_windres(&target_arch) {
            let mut cmd = Command::new(&windres);
            if let Some(bin_dir) = windres.parent() {
                let cur_path = env::var_os("PATH").unwrap_or_default();
                let mut paths = vec![bin_dir.to_path_buf()];
                paths.extend(env::split_paths(&cur_path));
                if let Ok(joined) = env::join_paths(paths) {
                    cmd.env("PATH", joined);
                }
            }
            let status = cmd
                .arg("--include-dir")
                .arg(&assets_dir)
                .arg("--input")
                .arg(&rc_path)
                .arg("--output-format=coff")
                .arg("--output")
                .arg(&obj_path)
                .status()
                .unwrap_or_else(|e| panic!("failed to run {}: {}", windres.display(), e));
            if !status.success() {
                panic!("windres failed with status {}", status);
            }
            println!("cargo:rustc-link-arg-bin=RL_Swapper={}", obj_path.display());
        } else if let Err(e) = write_resource_object(&ico_path, &obj_path, &target_arch, &version, &nums) {
            println!("cargo:warning=windres not found and pure-Rust resource embed failed: {}", e);
        } else {
            println!("cargo:rustc-link-arg-bin=RL_Swapper={}", obj_path.display());
        }
    } else if target_env == "msvc" {
        let Some(rc_exe) = find_msvc_rc(&target_arch) else {
            let obj_path = out_dir.join("app_resource.obj");
            if let Err(e) = write_resource_object(&ico_path, &obj_path, &target_arch, &version, &nums) {
                println!("cargo:warning=rc.exe not found and pure-Rust resource embed failed: {}", e);
            } else {
                println!("cargo:rustc-link-arg-bin=RL_Swapper={}", obj_path.display());
            }
            return;
        };
        let res_path = out_dir.join("app_resource.res");
        let status = Command::new(&rc_exe)
            .arg("/nologo")
            .arg("/c65001")
            .arg("/i")
            .arg(&assets_dir)
            .arg("/fo")
            .arg(&res_path)
            .arg(&rc_path)
            .status()
            .unwrap_or_else(|e| panic!("failed to run {}: {}", rc_exe.display(), e));
        if !status.success() {
            panic!("rc.exe failed with status {}", status);
        }
        println!("cargo:rustc-link-arg-bin=RL_Swapper={}", res_path.display());
    }
}

fn find_in_path(candidates: &[&str]) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        for name in candidates {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn find_windres(arch: &str) -> Option<PathBuf> {
    if let Some(p) = env::var_os("WINDRES").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let prefixed = if arch == "x86" {
        "i686-w64-mingw32-windres.exe"
    } else {
        "x86_64-w64-mingw32-windres.exe"
    };
    if let Some(p) = find_in_path(&[prefixed, "windres.exe", "windres"]) {
        return Some(p);
    }
    for dir in [r"C:\msys64\mingw64\bin", r"C:\mingw64\bin", r"C:\w64devkit\bin"] {
        for name in [prefixed, "windres.exe"] {
            let cand = Path::new(dir).join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn find_msvc_rc(arch: &str) -> Option<PathBuf> {
    if let Some(p) = env::var_os("RC").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    if let Some(p) = find_in_path(&["rc.exe"]) {
        return Some(p);
    }
    let sdk_arch = if arch == "x86" { "x86" } else { "x64" };
    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        let root_path = Path::new(root);
        if let Ok(entries) = fs::read_dir(root_path) {
            let mut dirs: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            dirs.reverse();
            for ver_dir in dirs {
                let cand = ver_dir.join(sdk_arch).join("rc.exe");
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

/// Match the VERSIONINFO in app_resource.rc when neither Windows resource compiler is available.
fn version_resource(version: &str, nums: &[u16]) -> Vec<u8> {
    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }
    fn align(buf: &mut Vec<u8>) {
        buf.resize((buf.len() + 3) & !3, 0);
    }
    // Text lengths are UTF-16 code units. Binary lengths and block sizes are bytes.
    fn block(key: &str, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
        let units = if text { value.len() / 2 } else { value.len() };
        let mut buf = vec![0, 0];
        buf.extend_from_slice(&u16::try_from(units).unwrap().to_le_bytes());
        buf.extend_from_slice(&u16::from(text).to_le_bytes());
        buf.extend(wide(key));
        align(&mut buf);
        buf.extend_from_slice(value);
        for child in children {
            align(&mut buf);
            buf.extend_from_slice(child);
        }
        let size = u16::try_from(buf.len()).expect("Windows version resource too large");
        buf[..2].copy_from_slice(&size.to_le_bytes());
        buf
    }

    let ms = (u32::from(nums[0]) << 16) | u32::from(nums[1]);
    let ls = (u32::from(nums[2]) << 16) | u32::from(nums[3]);
    // VS_FIXEDFILEINFO, including the numeric file and product versions.
    let fixed: Vec<u8> = [
        0xfeef04bd, 0x00010000, ms, ls, ms, ls, 0x3f, 0, 0x00040004, 1, 0, 0, 0,
    ].into_iter().flat_map(u32::to_le_bytes).collect();
    let strings = [
        ("CompanyName", "c1ya"),
        ("FileDescription", "RL Swapper"),
        ("FileVersion", version),
        ("InternalName", "RL_Swapper"),
        ("LegalCopyright", "MIT License (c) c1ya"),
        ("OriginalFilename", "RL_Swapper.exe"),
        ("ProductName", "RL Swapper"),
        ("ProductVersion", version),
    ].map(|(key, value)| block(key, true, &wide(value), &[]));
    let table = block("040904b0", true, &[], &strings);
    let translation = block("Translation", false, &[0x09, 0x04, 0xb0, 0x04], &[]);
    block("VS_VERSION_INFO", false, &fixed, &[
        block("StringFileInfo", true, &[], &[table]),
        block("VarFileInfo", true, &[], &[translation]),
    ])
}

/// Pure-Rust COFF resource writer for the icon group, its images and the app version.
fn write_resource_object(
    ico_path: &Path, out_obj: &Path, arch: &str, version: &str, nums: &[u16],
) -> Result<(), String> {
    let ico = fs::read(ico_path).map_err(|e| format!("read {}: {}", ico_path.display(), e))?;
    if ico.len() < 6 {
        return Err("ICO file too small".into());
    }
    let res_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if res_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return Err("Invalid ICO header".into());
    }

    let mut grp_payload = Vec::with_capacity(6 + count * 14);
    grp_payload.extend_from_slice(&0u16.to_le_bytes());
    grp_payload.extend_from_slice(&1u16.to_le_bytes());
    grp_payload.extend_from_slice(&(count as u16).to_le_bytes());

    let mut icon_payloads: Vec<&[u8]> = Vec::with_capacity(count);
    for i in 0..count {
        let off = 6 + i * 16;
        let bytes_in_res = u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]]) as usize;
        let img_off = u32::from_le_bytes([ico[off + 12], ico[off + 13], ico[off + 14], ico[off + 15]]) as usize;
        if img_off.checked_add(bytes_in_res).map_or(true, |end| end > ico.len()) {
            return Err(format!("ICO entry {} out of bounds", i));
        }
        icon_payloads.push(&ico[img_off..img_off + bytes_in_res]);
        grp_payload.extend_from_slice(&ico[off..off + 12]);
        grp_payload.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }

    // Each image, the group and the version have one US English language directory.
    let version_payload = version_resource(version, nums);
    let icon_name_dir_off = 16 + 3 * 8;
    let group_name_dir_off = icon_name_dir_off + 16 + (count as u32) * 8;
    let version_name_dir_off = group_name_dir_off + 16 + 8;
    let lang_dirs_off = version_name_dir_off + 16 + 8;
    let total_items = (count + 2) as u32;
    let data_entries_off = lang_dirs_off + total_items * 24;
    let payloads_off = data_entries_off + total_items * 16;

    let mut rsrc = Vec::with_capacity(payloads_off as usize + ico.len() + grp_payload.len() + 64);
    let push_dir_hdr = |buf: &mut Vec<u8>, n_id: u16| {
        buf.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
        buf.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
        buf.extend_from_slice(&0u16.to_le_bytes()); // MajorVersion
        buf.extend_from_slice(&0u16.to_le_bytes()); // MinorVersion
        buf.extend_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries
        buf.extend_from_slice(&n_id.to_le_bytes()); // NumberOfIdEntries
    };
    let push_dir_ent = |buf: &mut Vec<u8>, id: u32, off: u32, is_subdir: bool| {
        buf.extend_from_slice(&id.to_le_bytes());
        let v = if is_subdir { off | 0x8000_0000 } else { off };
        buf.extend_from_slice(&v.to_le_bytes());
    };

    // Root directory
    push_dir_hdr(&mut rsrc, 3);
    push_dir_ent(&mut rsrc, 3, icon_name_dir_off, true);  // RT_ICON
    push_dir_ent(&mut rsrc, 14, group_name_dir_off, true); // RT_GROUP_ICON
    push_dir_ent(&mut rsrc, 16, version_name_dir_off, true); // RT_VERSION

    // RT_ICON name directory
    push_dir_hdr(&mut rsrc, count as u16);
    for i in 0..count {
        push_dir_ent(&mut rsrc, (i + 1) as u32, lang_dirs_off + (i as u32) * 24, true);
    }

    // RT_GROUP_ICON name directory
    push_dir_hdr(&mut rsrc, 1);
    push_dir_ent(&mut rsrc, 1, lang_dirs_off + (count as u32) * 24, true);

    // RT_VERSION name directory
    push_dir_hdr(&mut rsrc, 1);
    push_dir_ent(&mut rsrc, 1, lang_dirs_off + (count as u32 + 1) * 24, true);

    // Language directories
    for i in 0..total_items {
        push_dir_hdr(&mut rsrc, 1);
        push_dir_ent(&mut rsrc, 0x0409, data_entries_off + i * 16, false);
    }

    // Compute payload offsets and emit IMAGE_RESOURCE_DATA_ENTRY structs + relocations
    let mut cur_payload_off = payloads_off;
    let mut reloc_vaddrs: Vec<u32> = Vec::with_capacity(total_items as usize);
    let mut all_payloads: Vec<&[u8]> = Vec::with_capacity(total_items as usize);
    all_payloads.extend_from_slice(&icon_payloads);
    all_payloads.push(&grp_payload);
    all_payloads.push(&version_payload);

    for (i, payload) in all_payloads.iter().enumerate() {
        let entry_off = data_entries_off + (i as u32) * 16;
        reloc_vaddrs.push(entry_off);
        rsrc.extend_from_slice(&cur_payload_off.to_le_bytes()); // OffsetToData (relocated via ADDR32NB)
        rsrc.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes()); // CodePage
        rsrc.extend_from_slice(&0u32.to_le_bytes()); // Reserved
        cur_payload_off += ((payload.len() as u32) + 3) & !3;
    }

    for payload in &all_payloads {
        rsrc.extend_from_slice(payload);
        while rsrc.len() % 4 != 0 {
            rsrc.push(0);
        }
    }

    // Assemble COFF object file
    let (machine, reloc_type): (u16, u16) = match arch {
        "x86" => (0x014c, 0x0007),     // IMAGE_FILE_MACHINE_I386, IMAGE_REL_I386_DIR32NB
        "aarch64" => (0xaa64, 0x0002), // IMAGE_FILE_MACHINE_ARM64, IMAGE_REL_ARM64_ADDR32NB
        _ => (0x8664, 0x0003),         // IMAGE_FILE_MACHINE_AMD64, IMAGE_REL_AMD64_ADDR32NB
    };

    let raw_data_off = 20u32 + 40u32;
    let reloc_off = raw_data_off + rsrc.len() as u32;
    let sym_off = reloc_off + (reloc_vaddrs.len() as u32) * 10;

    let mut obj = Vec::with_capacity(sym_off as usize + 18 + 4);
    // IMAGE_FILE_HEADER (20 bytes)
    obj.extend_from_slice(&machine.to_le_bytes());
    obj.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    obj.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    obj.extend_from_slice(&sym_off.to_le_bytes());
    obj.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSymbols
    obj.extend_from_slice(&0u16.to_le_bytes()); // SizeOfOptionalHeader
    obj.extend_from_slice(&0u16.to_le_bytes()); // Characteristics

    // IMAGE_SECTION_HEADER (40 bytes)
    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes()); // VirtualSize
    obj.extend_from_slice(&0u32.to_le_bytes()); // VirtualAddress
    obj.extend_from_slice(&(rsrc.len() as u32).to_le_bytes());
    obj.extend_from_slice(&raw_data_off.to_le_bytes());
    obj.extend_from_slice(&reloc_off.to_le_bytes());
    obj.extend_from_slice(&0u32.to_le_bytes()); // PointerToLinenumbers
    obj.extend_from_slice(&(reloc_vaddrs.len() as u16).to_le_bytes());
    obj.extend_from_slice(&0u16.to_le_bytes()); // NumberOfLinenumbers
    obj.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // CNT_INITIALIZED_DATA | MEM_READ

    // Section raw data
    obj.extend_from_slice(&rsrc);

    // Relocations (10 bytes each)
    for vaddr in reloc_vaddrs {
        obj.extend_from_slice(&vaddr.to_le_bytes());
        obj.extend_from_slice(&0u32.to_le_bytes()); // SymbolTableIndex 0 (".rsrc")
        obj.extend_from_slice(&reloc_type.to_le_bytes());
    }

    // Symbol table (18 bytes): static symbol ".rsrc" at section 1, value 0
    obj.extend_from_slice(b".rsrc\0\0\0");
    obj.extend_from_slice(&0u32.to_le_bytes()); // Value
    obj.extend_from_slice(&1i16.to_le_bytes()); // SectionNumber (1-based)
    obj.extend_from_slice(&0u16.to_le_bytes()); // Type
    obj.push(3); // IMAGE_SYM_CLASS_STATIC
    obj.push(0); // NumberOfAuxSymbols

    // Empty COFF string table (4-byte size = 4)
    obj.extend_from_slice(&4u32.to_le_bytes());

    fs::write(out_obj, obj).map_err(|e| format!("write {}: {}", out_obj.display(), e))
}
