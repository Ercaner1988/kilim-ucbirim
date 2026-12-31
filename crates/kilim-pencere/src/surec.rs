//! Kilim'in başlattığı yardımcı süreçler Kilim kapanınca (çökse bile) kapansın.

use std::process::Child;

/// `cocuk`u bu sürecin ömrüne bağlar: süreç nasıl biterse bitsin Windows onu da kapatır.
///
/// # Hatalar
/// İş nesnesi kurulamazsa ya da süreç ona eklenemezse Windows hatasını döndürür.
#[cfg(windows)]
pub fn omrunu_bagla(cocuk: &Child) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    // Tutamaç bilerek kapatılmaz: süreç bitince Windows kapatır, çocuklar da o an kapanır.
    static IS: OnceLock<usize> = OnceLock::new();
    let is = *IS.get_or_init(|| {
        let mut sinir = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        sinir.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: işaretçiler ya boş ya da çağrı boyunca yaşayan `sinir`i gösterir; boyu doğrudur.
        unsafe {
            let is = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            SetInformationJobObject(
                is,
                JobObjectExtendedLimitInformation,
                (&raw const sinir).cast(),
                size_of_val(&sinir) as u32,
            );
            is as usize
        }
    });
    // SAFETY: `cocuk` yaşadığı sürece tutamacı geçerlidir; `is` hiç kapatılmaz.
    if unsafe { AssignProcessToJobObject(is as _, cocuk.as_raw_handle().cast()) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn omrunu_bagla(_cocuk: &Child) -> std::io::Result<()> {
    Ok(())
}
