//! 常见错误代码的含义。只收录有公开文档、含义明确的代码。

/// 蓝屏代码：名称和常见起因。名称以 Windows SDK 的 `bugcodes.h` 为准。
pub fn bugcheck(code: u64) -> Option<(&'static str, &'static str)> {
    const DRIVER: &str = "驱动程序问题";
    const DRIVER_OR_MEMORY: &str = "驱动程序或内存问题";
    const GRAPHICS: &str = "显卡或显卡驱动问题";
    const DISK: &str = "硬盘、数据线或存储驱动问题";
    Some(match code {
        0x01 => ("APC_INDEX_MISMATCH", DRIVER),
        0x0A => ("IRQL_NOT_LESS_OR_EQUAL", DRIVER_OR_MEMORY),
        0x12 => ("TRAP_CAUSE_UNKNOWN", DRIVER_OR_MEMORY),
        0x18 => ("REFERENCE_BY_POINTER", DRIVER),
        0x19 => ("BAD_POOL_HEADER", DRIVER_OR_MEMORY),
        0x1A => ("MEMORY_MANAGEMENT", "内存问题，也可能是驱动写坏了内存"),
        0x1E => ("KMODE_EXCEPTION_NOT_HANDLED", DRIVER),
        0x23 => ("FAT_FILE_SYSTEM", DISK),
        0x24 => ("NTFS_FILE_SYSTEM", DISK),
        0x2E => ("DATA_BUS_ERROR", "内存或主板问题"),
        0x3B => ("SYSTEM_SERVICE_EXCEPTION", DRIVER),
        0x3D => ("INTERRUPT_EXCEPTION_NOT_HANDLED", DRIVER),
        0x4A => ("IRQL_GT_ZERO_AT_SYSTEM_SERVICE", DRIVER),
        0x4E => ("PFN_LIST_CORRUPT", "内存问题，也可能是驱动写坏了内存"),
        0x50 => ("PAGE_FAULT_IN_NONPAGED_AREA", DRIVER_OR_MEMORY),
        0x51 => ("REGISTRY_ERROR", "注册表损坏或硬盘读取出错"),
        0x5C => ("HAL_INITIALIZATION_FAILED", "主板 BIOS 或硬件不兼容"),
        0x74 => ("BAD_SYSTEM_CONFIG_INFO", "注册表或启动配置损坏"),
        0x77 => ("KERNEL_STACK_INPAGE_ERROR", DISK),
        0x7A => ("KERNEL_DATA_INPAGE_ERROR", DISK),
        0x7B => ("INACCESSIBLE_BOOT_DEVICE", "系统盘或存储驱动问题"),
        0x7E => ("SYSTEM_THREAD_EXCEPTION_NOT_HANDLED", DRIVER),
        0x7F => (
            "UNEXPECTED_KERNEL_MODE_TRAP",
            "内存、超频不稳定，或驱动程序问题",
        ),
        0x80 => ("NMI_HARDWARE_FAILURE", "硬件故障"),
        0x8E => ("KERNEL_MODE_EXCEPTION_NOT_HANDLED", DRIVER_OR_MEMORY),
        0x9C => ("MACHINE_CHECK_EXCEPTION", "处理器、内存或供电问题"),
        0x9F => (
            "DRIVER_POWER_STATE_FAILURE",
            "驱动程序在睡眠、唤醒或关机时出错",
        ),
        0xA0 => ("INTERNAL_POWER_ERROR", "电源管理或睡眠出错"),
        0xA5 => ("ACPI_BIOS_ERROR", "主板 BIOS 问题"),
        0xBE => ("ATTEMPTED_WRITE_TO_READONLY_MEMORY", DRIVER),
        0xC1 => ("SPECIAL_POOL_DETECTED_MEMORY_CORRUPTION", DRIVER),
        0xC2 => ("BAD_POOL_CALLER", DRIVER),
        0xC4 => (
            "DRIVER_VERIFIER_DETECTED_VIOLATION",
            "“驱动程序验证程序”查出某个驱动有错",
        ),
        0xC5 => ("DRIVER_CORRUPTED_EXPOOL", DRIVER),
        0xC9 => (
            "DRIVER_VERIFIER_IOMANAGER_VIOLATION",
            "“驱动程序验证程序”查出某个驱动有错",
        ),
        0xCE => (
            "DRIVER_UNLOADED_WITHOUT_CANCELLING_PENDING_OPERATIONS",
            DRIVER,
        ),
        0xD1 => (
            "DRIVER_IRQL_NOT_LESS_OR_EQUAL",
            "驱动程序问题，常见于网卡驱动",
        ),
        0xD5 => ("DRIVER_PAGE_FAULT_IN_FREED_SPECIAL_POOL", DRIVER),
        0xDE => ("POOL_CORRUPTION_IN_FILE_AREA", DRIVER),
        0xE2 => ("MANUALLY_INITIATED_CRASH", "有人用键盘或工具手动触发"),
        0xEA => ("THREAD_STUCK_IN_DEVICE_DRIVER", GRAPHICS),
        0xED => ("UNMOUNTABLE_BOOT_VOLUME", "系统盘的文件系统损坏或硬盘问题"),
        0xEF => (
            "CRITICAL_PROCESS_DIED",
            "关键系统进程意外退出，常见于系统文件损坏或硬盘问题",
        ),
        0xF4 => (
            "CRITICAL_OBJECT_TERMINATION",
            "关键系统进程意外退出，常见于硬盘掉线",
        ),
        0xF7 => ("DRIVER_OVERRAN_STACK_BUFFER", DRIVER),
        0xFC => ("ATTEMPTED_EXECUTE_OF_NOEXECUTE_MEMORY", DRIVER),
        0xFE => ("BUGCODE_USB_DRIVER", "USB 设备或它的驱动问题"),
        0x101 => (
            "CLOCK_WATCHDOG_TIMEOUT",
            "处理器的某个核心没有响应，超频时更常见",
        ),
        0x109 => ("CRITICAL_STRUCTURE_CORRUPTION", DRIVER_OR_MEMORY),
        0x10D => ("WDF_VIOLATION", DRIVER),
        0x10E => ("VIDEO_MEMORY_MANAGEMENT_INTERNAL", GRAPHICS),
        0x113 => ("VIDEO_DXGKRNL_FATAL_ERROR", GRAPHICS),
        0x116 => ("VIDEO_TDR_FAILURE", "显卡或显卡驱动没有响应"),
        0x117 => ("VIDEO_TDR_TIMEOUT_DETECTED", "显卡或显卡驱动没有响应"),
        0x119 => ("VIDEO_SCHEDULER_INTERNAL_ERROR", GRAPHICS),
        0x122 => ("WHEA_INTERNAL_ERROR", "硬件错误报告机制出错"),
        0x124 => (
            "WHEA_UNCORRECTABLE_ERROR",
            "处理器、内存或主板报告了硬件错误",
        ),
        0x12B => ("FAULTY_HARDWARE_CORRUPTED_PAGE", "内存硬件问题"),
        0x133 => ("DPC_WATCHDOG_VIOLATION", "驱动程序占用处理器过久"),
        0x139 => ("KERNEL_SECURITY_CHECK_FAILURE", DRIVER_OR_MEMORY),
        0x13A => ("KERNEL_MODE_HEAP_CORRUPTION", DRIVER_OR_MEMORY),
        0x141 => ("VIDEO_ENGINE_TIMEOUT_DETECTED", "显卡或显卡驱动没有响应"),
        0x144 => ("BUGCODE_USB3_DRIVER", "USB 设备或它的驱动问题"),
        0x14F => ("PDC_WATCHDOG_TIMEOUT", "睡眠或唤醒时系统组件没有响应"),
        0x154 => ("UNEXPECTED_STORE_EXCEPTION", "硬盘或内存问题"),
        0x18B => ("SECURE_KERNEL_ERROR", DRIVER_OR_MEMORY),
        0x193 => ("VIDEO_DXGKRNL_LIVEDUMP", GRAPHICS),
        0x1A8 => ("VIDEO_DXGKRNL_BLACK_SCREEN_LIVEDUMP", GRAPHICS),
        0x1CA => (
            "SYNTHETIC_WATCHDOG_TIMEOUT",
            "整个系统长时间没有响应，多见于虚拟机",
        ),
        0x1D3 => (
            "WFP_INVALID_OPERATION",
            "杀毒、代理等网络过滤软件的驱动问题",
        ),
        0x1D5 => ("DRIVER_PNP_WATCHDOG", "某个设备的驱动没有响应"),
        _ => return None,
    })
}

/// `0x0000009F DRIVER_POWER_STATE_FAILURE`；不认识的代码只有数字。
pub fn bugcheck_label(code: u64) -> String {
    match bugcheck(code) {
        Some((name, _)) => format!("0x{code:08X} {name}"),
        None => format!("0x{code:08X}"),
    }
}

/// 更新失败的结果代码。
pub struct UpdateError {
    pub meaning: &'static str,
    pub advice: &'static str,
    /// 不是故障：系统会自己重试，或者本来就不需要装。
    pub harmless: bool,
}

/// 名称以 Windows SDK 的 `wuerror.h` 和 `winerror.h` 为准。
pub fn update(code: u32) -> Option<UpdateError> {
    const RETRY: &str = "先重启电脑再检查更新；仍然失败就运行 Windows 更新疑难解答";
    const REPAIR: &str =
        "用管理员终端依次运行 DISM /Online /Cleanup-Image /RestoreHealth 和 sfc /scannow，再重试";
    let (meaning, advice, harmless) = match code {
        0x8007_045B | 0x8024_001E => ("安装时系统正在关机", "下次会自动重试", true),
        0x8024_0017 => (
            "这个更新已经不适用，多半是装上了更新的版本",
            "不用处理",
            true,
        ),
        0x8024_2014 => ("更新要重启后才算完成", "重启电脑", true),
        0x8007_3D02 => (
            "应用当时正在运行，没法替换它的文件",
            "完全退出这个应用（包括托盘里的），再到 Microsoft Store 里更新",
            false,
        ),
        0x8007_3D06 => ("已经装了更新的版本", "不用处理", true),
        0x8007_3CF3 => (
            "它依赖的组件有冲突或缺失",
            "到 Microsoft Store 里重试；仍然失败就重装这个应用",
            false,
        ),
        0x8007_3CF9 => (
            "应用安装失败",
            "到 Microsoft Store 里重试；仍然失败就重装这个应用",
            false,
        ),
        0x8007_0002 => ("找不到更新需要的文件", RETRY, false),
        0x8007_0005 => (
            "没有权限写入需要更新的文件",
            "暂时关闭第三方杀毒软件后重试",
            false,
        ),
        0x8007_0020 => ("需要更新的文件正被其他程序占用", RETRY, false),
        0x8007_0070 => ("磁盘空间不足", "清理系统盘后重试", false),
        0x8007_0643 => ("更新自带的安装程序执行失败", RETRY, false),
        0x8007_3712 => ("系统的组件存储已损坏", REPAIR, false),
        0x800F_081F => ("找不到修复系统组件所需的源文件", REPAIR, false),
        0x8007_05B4 => ("安装超时", RETRY, false),
        0x8024_0016 => (
            "另一个安装正在进行，或者有更新等着重启",
            "重启电脑后重试",
            false,
        ),
        0x8024_0022 => ("这一批更新全部失败", RETRY, false),
        0x8024_200B => ("更新自带的安装程序执行失败", RETRY, false),
        0x8024_0034 => ("更新没有下载完整", "检查网络后重试", false),
        0x8024_402C | 0x8024_0438 => ("连不上更新服务器", "检查网络和代理设置后重试", false),
        _ => return None,
    };
    Some(UpdateError {
        meaning,
        advice,
        harmless,
    })
}

/// 程序崩溃时的异常代码。
pub fn exception(code: u32) -> Option<&'static str> {
    Some(match code {
        0xC000_0005 => "访问了无效的内存地址",
        0xC000_0006 => "读取文件时出错，文件所在的磁盘或网络盘可能有问题",
        0xC000_001D => "执行了处理器不支持的指令",
        0xC000_0094 => "整数除以零",
        0xC000_00FD => "栈空间耗尽，多半是无限递归",
        0xC000_0135 => "缺少程序需要的 DLL",
        0xC000_0142 => "DLL 初始化失败",
        0xC000_0374 => "堆内存已损坏",
        0xC000_0409 => "程序检测到自身状态异常，主动终止",
        0xC000_027B => "应用内部出现未处理的错误",
        0xC000_0602 => "程序检测到严重错误，主动终止",
        0x4000_0015 => "程序主动异常终止",
        0x8000_0003 => "触发断点，通常是程序内部检查没有通过",
        0xE043_4352 => ".NET 程序有未处理的异常",
        0xE06D_7363 => "C++ 程序有未处理的异常",
        _ => return None,
    })
}

/// 解析十六进制代码，可带 `0x` 前缀。
pub fn hex(text: &str) -> Option<u64> {
    let text = text.trim();
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u64::from_str_radix(digits, 16).ok()
}

/// 32 位结果代码：`0x80073d02`，或者按有符号数写成的十进制 `-2147009278`。
pub fn result(text: &str) -> Option<u32> {
    let text = text.trim();
    match text.get(..2) {
        Some("0x" | "0X") => hex(text).map(|n| n as u32),
        _ => text.parse::<i64>().ok().map(|n| n as u32),
    }
}

/// 参数里的 `%%50` 是系统错误码，取其数字并查出系统给的说明。
pub fn win32(text: &str) -> Option<(u32, String)> {
    let code: u32 = text.trim().strip_prefix("%%")?.parse().ok()?;
    Some((code, system_text(code)))
}

/// 系统对错误代码的说明，语言随 Windows 的显示语言。也接受 HRESULT。
pub fn system_text(code: u32) -> String {
    let full = std::io::Error::from_raw_os_error(code as i32).to_string();
    // 标准库会附上“ (os error 50)”，界面上已单独显示代码。
    let text = full.split(" (os error").next().unwrap_or(&full).trim();
    text.to_owned()
}
