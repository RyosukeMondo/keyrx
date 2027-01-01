//! Simulated RAWKEYBOARD events only. No keyboard is opened or registered.
use keyrx_os_windows::keys::Raw;

#[test]
fn compact_jis_positions_in_registration_order() {
    // Scan set 1, E0/E1 prefixes. Fn has no assumed OS event.
    let codes: &[&[u16]] = &[
        &[
            1, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x57, 0x58, 0xe037,
            0xe045, 0xe11d, 0xe053,
        ],
        &[0x29, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 0x7d, 14],
        &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28],
        &[0x3a, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 0x2b],
        &[
            0x2a, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 0x73, 0xe048, 0x36,
        ],
        &[
            0x1d, 0xe05b, 0x38, 0x7b, 0x39, 0x79, 0x70, 0xe038, 0xe05d, 0xe04b, 0xe050, 0xe04d,
        ],
    ];
    let rows = include_str!("compact_jis.txt").lines();
    assert_eq!(rows.clone().count(), codes.len());
    let mut seen = std::collections::HashSet::new();
    for (row, keys) in rows.zip(codes) {
        let expected: Vec<_> = row.split_whitespace().filter(|k| *k != "Fn").collect();
        let got: Vec<_> = keys
            .iter()
            .flat_map(|&scan| {
                let flags = match scan >> 8 {
                    0xe0 => 2,
                    0xe1 => 4,
                    _ => 0,
                };
                [flags, flags | 1]
                    .into_iter()
                    .filter_map(move |f| Raw::told(scan & 255, f, 0, 0, 0))
            })
            .filter(|event| event.down)
            .filter_map(|event| event.place().key()?.name())
            .filter(|name| seen.insert(*name))
            .collect();
        assert_eq!(got, expected);
    }
    assert_eq!(seen.len(), 85);
}
