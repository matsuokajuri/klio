//! 样本按 kd 核对过的布局现造，同样的内容 kd 能正常打开并认出其中的驱动。

use super::*;

const KERNEL: u64 = 0xFFFF_F800_0000_0000;

struct Sample {
    code: u32,
    params: [u64; 4],
    instruction: u64,
    stack: Vec<u64>,
    ticks: u64,
    form: u32,
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            code: 0xD1,
            params: [0x28, 2, 0, KERNEL + 0x1400_1234],
            instruction: KERNEL + 0x1400_1234,
            stack: Vec::new(),
            // 2025-12-21T12:06:24Z
            ticks: 134_107_923_840_000_000,
            form: 4,
        }
    }
}

const MODULES: [(&str, u64, u32); 5] = [
    ("ntoskrnl.exe", KERNEL + 0x1000_0000, 0x145_0000),
    ("Wdf01000.sys", KERNEL + 0x1300_0000, 0xE_0000),
    ("badvendor.sys", KERNEL + 0x1400_0000, 0x5_2000),
    ("dxgkrnl.sys", KERNEL + 0x1500_0000, 0x40_0000),
    ("nvlddmkm.sys", KERNEL + 0x1600_0000, 0x400_0000),
];

impl Sample {
    fn build(&self) -> Vec<u8> {
        let mut out = vec![0u8; 0x3000];
        fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
            out[at..at + bytes.len()].copy_from_slice(bytes);
        }
        let p32 = |out: &mut [u8], at, v: u32| put(out, at, &v.to_le_bytes());
        let p64 = |out: &mut [u8], at, v: u64| put(out, at, &v.to_le_bytes());
        put(&mut out, 0, b"PAGEDU64");
        p32(&mut out, 0x0C, 26100);
        p32(&mut out, 0x30, 0x8664);
        p32(&mut out, 0x34, 16);
        p32(&mut out, 0x38, self.code);
        for (n, value) in self.params.into_iter().enumerate() {
            p64(&mut out, 0x40 + n * 8, value);
        }
        p64(&mut out, 0x348 + 0xF8, self.instruction);
        p32(&mut out, 0xF98, self.form);
        p64(&mut out, 0xFA8, self.ticks);
        p64(&mut out, 0x1030, 36_000_000_000);

        let stack = out.len();
        out.extend(self.stack.iter().flat_map(|v| v.to_le_bytes()));
        let mut names = Vec::new();
        for (name, ..) in MODULES {
            names.push(out.len());
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
            out.extend([0, 0]);
        }
        let list = out.len();
        for ((_, base, size), name) in MODULES.into_iter().zip(names) {
            let mut entry = [0u8; 0x90];
            p32(&mut entry, 0, name as u32);
            p64(&mut entry, 0x38, base);
            p32(&mut entry, 0x48, size);
            out.extend(entry);
        }
        p32(&mut out, 0x2028, stack as u32);
        p32(&mut out, 0x202C, self.stack.len() as u32 * 8);
        p32(&mut out, 0x2030, list as u32);
        p32(&mut out, 0x2034, MODULES.len() as u32);
        out
    }

    fn judge(&self) -> Verdict {
        super::judge(&parse(&self.build()).unwrap(), known)
    }
}

fn known(name: &str) -> Option<Maker> {
    (name == "nvlddmkm.sys").then(|| Maker {
        company: "NVIDIA Corporation".into(),
        product: "NVIDIA Windows Kernel Mode Driver".into(),
        version: "32.0.15.9000".into(),
    })
}

#[test]
fn a_small_dump_is_read_in_full() {
    let dump = parse(&Sample::default().build()).unwrap();
    assert_eq!((dump.form, dump.code), (Form::Small, 0xD1));
    assert_eq!(dump.time, "2025-12-21T12:06:24Z".parse().unwrap());
    assert_eq!(dump.uptime, SignedDuration::from_hours(1));
    assert_eq!((dump.build, dump.processors), (26100, 16));
    let names: Vec<_> = dump.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, MODULES.map(|(name, ..)| name));
    let at = |address| dump.module_at(address).map(|m| m.name.as_str());
    assert_eq!(at(KERNEL + 0x1405_1FFF), Some("badvendor.sys"));
    assert_eq!(at(KERNEL + 0x1405_2000), None);
}

#[test]
fn the_driver_holding_the_faulting_instruction_is_blamed() {
    let verdict = Sample::default().judge();
    assert_eq!(verdict.suspects[0].name, "badvendor.sys");
    assert_eq!(verdict.suspects[0].place, Place::Fault);
    assert!(verdict.headline.contains("很可能是 badvendor.sys"));
    let spot = verdict.facts.iter().find(|(l, _)| *l == "出错位置");
    assert_eq!(spot.unwrap().1, "badvendor.sys+0x1234");
}

#[test]
fn a_driver_only_seen_on_the_stack_is_not_convicted() {
    // 出错的指令在内核里，栈上依次经过框架和两个第三方驱动。
    let nt = KERNEL + 0x1041_2345;
    let sample = Sample {
        code: 0x1000_007E,
        params: [0xC000_0005, nt, 0, 0],
        instruction: nt,
        stack: vec![
            0,
            nt + 5,
            KERNEL + 0x1300_4567,
            KERNEL + 0x1600_0010,
            KERNEL + 0x1400_1300,
            KERNEL + 0x1600_0020,
        ],
        ..Sample::default()
    };
    let verdict = sample.judge();
    let names: Vec<_> = verdict
        .suspects
        .iter()
        .map(|s| (&*s.name, s.place))
        .collect();
    assert_eq!(
        names,
        [
            ("nvlddmkm.sys", Place::Stack),
            ("badvendor.sys", Place::Stack)
        ]
    );
    assert!(verdict.headline.contains("还不能确定"));
    assert!(verdict.headline.contains("NVIDIA Corporation"));
    // 带标志位的代码仍然认得出来。
    assert!(verdict.facts[0].1.contains("SYSTEM_THREAD_EXCEPTION"));
}

#[test]
fn a_named_driver_beats_the_stack() {
    let sample = Sample {
        code: 0x116,
        params: [0xFFFF_A300_0000_0000, KERNEL + 0x1612_0000, 0, 4],
        instruction: KERNEL + 0x1000_0100,
        stack: vec![KERNEL + 0x1400_1300],
        ..Sample::default()
    };
    let verdict = sample.judge();
    assert_eq!(verdict.suspects[0].name, "nvlddmkm.sys");
    assert_eq!(verdict.suspects[0].place, Place::Named);
    assert!(verdict.advice[0].contains("NVIDIA Windows Kernel Mode Driver"));
}

#[test]
fn hardware_errors_blame_no_driver() {
    let sample = Sample {
        code: 0x124,
        params: [0, 0, 0, 0],
        stack: vec![KERNEL + 0x1400_1300],
        ..Sample::default()
    };
    let verdict = sample.judge();
    assert!(verdict.suspects.is_empty());
    assert!(verdict.headline.contains("硬件"));
    assert!(verdict.reasons[0].contains("机器检查"));
}

#[test]
fn only_windows_parts_means_no_answer() {
    let nt = KERNEL + 0x1041_2345;
    let sample = Sample {
        code: 0x1A,
        params: [0x41792, nt, 0, 0],
        instruction: nt,
        stack: vec![nt, KERNEL + 0x1500_0040],
        ..Sample::default()
    };
    let verdict = sample.judge();
    assert_eq!(verdict.headline, "看不出是哪个驱动");
}

#[test]
fn a_large_dump_gives_only_the_code() {
    let mut bytes = Sample {
        form: 6,
        instruction: 0,
        ..Sample::default()
    }
    .build();
    bytes.truncate(HEADER);
    let dump = parse(&bytes).unwrap();
    assert_eq!(dump.form, Form::Large);
    assert!(super::judge(&dump, known).headline.contains("只看得到"));
}

#[test]
fn broken_files_never_panic() {
    let whole = Sample {
        stack: vec![KERNEL + 0x1400_1300; 64],
        ..Sample::default()
    }
    .build();
    // 从任何地方截断，或者任何一个偏移量被改坏，都只会少读到东西。
    for end in (0..whole.len()).step_by(37) {
        let _ = parse(&whole[..end]);
    }
    for at in (0x2000..0x2080).step_by(4) {
        for value in [0xFFFF_FFFFu32, 0x7FFF_FFF0, 0x3001, 0] {
            let mut bytes = whole.clone();
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            if let Ok(dump) = parse(&bytes) {
                super::judge(&dump, known);
            }
        }
    }
    let error = |bytes: &[u8]| parse(bytes).unwrap_err().to_string();
    assert!(error(b"MDMP____").contains("程序崩溃"));
    assert!(error(b"PAGEDUMP").contains("32 位"));
    assert!(error(b"").contains("不是蓝屏转储"));
    assert!(error(&whole[..100]).contains("不完整"));
}

#[test]
fn the_dump_of_one_crash_is_found_by_its_time() {
    let folder = std::env::temp_dir().join(format!("klio-dumps-{}", std::process::id()));
    fs::create_dir_all(folder.join("WATCHDOG")).unwrap();
    let hour = 36_000_000_000;
    let base = Sample::default().ticks;
    let save = |name: &str, ticks, form| {
        let sample = Sample {
            ticks,
            form,
            ..Sample::default()
        };
        fs::write(folder.join(name), sample.build()).unwrap();
    };
    save("early.dmp", base - 24 * hour, 4);
    save("large.dmp", base, 6);
    save("small.dmp", base, 4);
    save("WATCHDOG\\live.DMP", base + 24 * hour, 4);
    fs::write(folder.join("note.txt"), "PAGEDU64").unwrap();
    fs::write(folder.join("broken.dmp"), "PAGEDU64").unwrap();

    let places = [folder.clone(), folder.join("missing")];
    let near = |hours: i64| {
        let time = Timestamp::from_second(1_766_318_784 + hours * 3600).unwrap();
        let margin = SignedDuration::from_mins(2);
        pick(&places, time - margin, time + margin)
    };
    let results = [near(0), near(-24), near(24), near(5)];
    let whole = read(&folder.join("small.dmp")).unwrap().len();
    let head = read(&folder.join("large.dmp")).unwrap().len();
    fs::remove_dir_all(&folder).unwrap();
    let file = |name| Found::File(folder.join(name));
    assert_eq!(
        results,
        [
            file("small.dmp"),
            file("early.dmp"),
            file("WATCHDOG\\live.DMP"),
            Found::Nothing
        ]
    );
    assert!(whole > HEADER && head == HEADER);
}
