use std::ffi::c_void;
type Handle = *mut c_void;
#[link(name = "kernel32")]
extern "system" {
    fn BeginUpdateResourceW(path: *const u16, del: i32) -> Handle;
    fn EndUpdateResourceW(h: Handle, discard: i32) -> i32;
    fn UpdateResourceW(
        h: Handle,
        kind: *const u16,
        id: *const u16,
        lang: u16,
        data: *const u8,
        size: u32,
    ) -> i32;
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let name: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let ico = include_bytes!("logo.ico");
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut group = ico[..6].to_vec();
    let mut resources = Vec::new();
    for i in 0..n {
        let start = 6 + 16 * i;
        let word = |idx: usize| u32::from_le_bytes(ico[idx..idx + 4].try_into().unwrap()) as usize;
        let pos = word(start + 12);
        let len = word(start + 8);
        resources.push((3usize, i + 1, &ico[pos..pos + len]));
        group.extend_from_slice(&ico[start..start + 12]);
        group.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }
    resources.push((14, 1, &group));
    unsafe {
        let h = BeginUpdateResourceW(name.as_ptr(), 0);
        assert!(!h.is_null());
        for (ty, id, data) in resources {
            if UpdateResourceW(
                h,
                ty as *const u16,
                id as *const u16,
                1033,
                data.as_ptr(),
                data.len() as u32,
            ) == 0
            {
                let err = std::io::Error::last_os_error();
                EndUpdateResourceW(h, 1);
                panic!("{err}");
            }
        }
        assert_ne!(EndUpdateResourceW(h, 0), 0);
    }
    let b = std::fs::read(&path).unwrap();
    let pe = u32::from_le_bytes(b[60..64].try_into().unwrap()) as usize;
    assert_eq!(&b[pe..pe + 6], b"PE\0\0\x64\x86");
    assert_eq!(b[pe + 92], 2);
    assert!(b.windows(group.len()).any(|z| z == group));
    println!("Windows x64, GUI, {n} icons, {} bytes", b.len());
}
