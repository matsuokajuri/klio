//! 常见错误代码的含义。只收录有公开文档、含义明确的代码。

/// 蓝屏代码：名称和常见起因。
pub fn bugcheck(code: u64) -> Option<(&'static str, &'static str)> {
    Some(match code {
        0x0A => ("IRQL_NOT_LESS_OR_EQUAL", "驱动程序或内存问题"),
        0x19 => ("BAD_POOL_HEADER", "驱动程序或内存问题"),
        0x1A => ("MEMORY_MANAGEMENT", "内存问题"),
        0x1E => ("KMODE_EXCEPTION_NOT_HANDLED", "驱动程序问题"),
        0x3B => ("SYSTEM_SERVICE_EXCEPTION", "驱动程序问题"),
        0x50 => ("PAGE_FAULT_IN_NONPAGED_AREA", "驱动程序或内存问题"),
        0x7A => ("KERNEL_DATA_INPAGE_ERROR", "硬盘或数据线问题"),
        0x7B => ("INACCESSIBLE_BOOT_DEVICE", "系统盘或存储驱动问题"),
        0x7E => ("SYSTEM_THREAD_EXCEPTION_NOT_HANDLED", "驱动程序问题"),
        0x9F => ("DRIVER_POWER_STATE_FAILURE", "驱动程序在睡眠或唤醒时出错"),
        0xC2 => ("BAD_POOL_CALLER", "驱动程序问题"),
        0xD1 => (
            "DRIVER_IRQL_NOT_LESS_OR_EQUAL",
            "驱动程序问题，常见于网卡驱动",
        ),
        0xEF => ("CRITICAL_PROCESS_DIED", "关键系统进程意外退出"),
        0xF7 => ("DRIVER_OVERRAN_STACK_BUFFER", "驱动程序问题"),
        0x101 => ("CLOCK_WATCHDOG_TIMEOUT", "处理器没有响应，超频时更常见"),
        0x116 => ("VIDEO_TDR_FAILURE", "显卡或显卡驱动没有响应"),
        0x119 => ("VIDEO_SCHEDULER_INTERNAL_ERROR", "显卡或显卡驱动问题"),
        0x124 => (
            "WHEA_UNCORRECTABLE_ERROR",
            "处理器、内存或主板报告了硬件错误",
        ),
        0x133 => ("DPC_WATCHDOG_VIOLATION", "驱动程序占用处理器过久"),
        0x139 => ("KERNEL_SECURITY_CHECK_FAILURE", "驱动程序或内存问题"),
        0x154 => ("UNEXPECTED_STORE_EXCEPTION", "硬盘或内存问题"),
        _ => return None,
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

/// 参数里的 `%%50` 是系统错误码，取其数字并查出系统给的说明。
pub fn win32(text: &str) -> Option<(u32, String)> {
    let code: u32 = text.trim().strip_prefix("%%")?.parse().ok()?;
    let full = std::io::Error::from_raw_os_error(code as i32).to_string();
    // 标准库会附上“ (os error 50)”，界面上已单独显示代码。
    let text = full.split(" (os error").next().unwrap_or(&full).trim();
    Some((code, text.to_owned()))
}
