use std::error::Error;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, HLOCAL, LocalFree, RPC_E_CHANGED_MODE, S_FALSE, S_OK,
    VARIANT_FALSE, VARIANT_TRUE,
};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, ITaskFolder, ITaskService, TASK_ACTION_EXEC, TASK_CREATE_OR_UPDATE,
    TASK_INSTANCES_PARALLEL, TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_HIGHEST,
    TASK_TRIGGER_LOGON, TaskScheduler,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, HRESULT, Interface};

const TASK_DELAY: &str = "PT5S";
const TASK_DESCRIPTION: &str = "Macaps: Auto-start on boot (Administrator privileges)";

/// `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`，用于识别“任务不存在”
const HRESULT_FILE_NOT_FOUND: HRESULT = HRESULT::from_components(1, 7, ERROR_FILE_NOT_FOUND.0);

pub fn registered_command() -> Result<Option<PathBuf>, Box<dyn Error>> {
    let name = task_name()?;

    with_task_service(|service| {
        let folder = root_folder(service)?;
        let task = match unsafe { folder.GetTask(&BSTR::from(name.as_str())) } {
            Ok(task) => task,
            Err(error) if error.code() == HRESULT_FILE_NOT_FOUND => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        let definition = unsafe { task.Definition()? };
        let actions = unsafe { definition.Actions()? };
        let mut count = 0;
        unsafe { actions.Count(&mut count)? };
        if count < 1 {
            return Ok(None);
        }
        let action = unsafe { actions.get_Item(1)? };
        let exec: IExecAction = action.cast()?;
        let mut path = BSTR::new();
        unsafe { exec.Path(&mut path)? };
        Ok(Some(PathBuf::from(String::try_from(&path)?)))
    })
}

/// 创建 (或覆盖) 当前用户登录时以最高权限运行的任务
pub fn register(exe: &Path) -> Result<(), Box<dyn Error>> {
    let sid = current_user_sid()?;
    let name = format!("Macaps-{sid}");
    let exe = exe.to_path_buf();
    let exe_bstr = bstr_from_path(&exe);
    let working_dir = exe.parent().map(bstr_from_path).unwrap_or_default();

    with_task_service(|service| {
        let folder = root_folder(service)?;
        let definition = unsafe { service.NewTask(0)? };

        let registration = unsafe { definition.RegistrationInfo()? };
        unsafe {
            registration.SetAuthor(&BSTR::from("Macaps"))?;
            registration.SetDescription(&BSTR::from(TASK_DESCRIPTION))?;
        }

        let principal = unsafe { definition.Principal()? };
        unsafe {
            principal.SetUserId(&BSTR::from(sid.as_str()))?;
            principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
            principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;
        }

        let settings = unsafe { definition.Settings()? };
        unsafe {
            settings.SetEnabled(VARIANT_TRUE)?;
            settings.SetStartWhenAvailable(VARIANT_TRUE)?;
            settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
            settings.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;
            settings.SetExecutionTimeLimit(&BSTR::from("PT0S"))?;
            settings.SetMultipleInstances(TASK_INSTANCES_PARALLEL)?;
        }

        let triggers = unsafe { definition.Triggers()? };
        let trigger = unsafe { triggers.Create(TASK_TRIGGER_LOGON)? };
        let logon: ILogonTrigger = trigger.cast()?;
        unsafe {
            logon.SetUserId(&BSTR::from(sid.as_str()))?;
            logon.SetDelay(&BSTR::from(TASK_DELAY))?;
            trigger.SetEnabled(VARIANT_TRUE)?;
        }

        let actions = unsafe { definition.Actions()? };
        let action = unsafe { actions.Create(TASK_ACTION_EXEC)? };
        let exec: IExecAction = action.cast()?;
        unsafe {
            exec.SetPath(&exe_bstr)?;
            exec.SetWorkingDirectory(&working_dir)?;
        }

        let empty = VARIANT::default();
        unsafe {
            folder.RegisterTaskDefinition(
                &BSTR::from(name.as_str()),
                &definition,
                TASK_CREATE_OR_UPDATE.0,
                &empty,
                &empty,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &empty,
            )?;
        }
        Ok(())
    })
}

/// 删除当前用户的自启动任务, 任务不存在时返回 false
pub fn remove() -> Result<bool, Box<dyn Error>> {
    let name = task_name()?;
    with_task_service(|service| {
        let folder = root_folder(service)?;
        match unsafe { folder.DeleteTask(&BSTR::from(name.as_str()), 0) } {
            Ok(_) => Ok(true),
            Err(error) if error.code() == HRESULT_FILE_NOT_FOUND => Ok(false),
            Err(error) => Err(error.into()),
        }
    })
}

fn task_name() -> Result<String, Box<dyn Error>> {
    Ok(format!("Macaps-{}", current_user_sid()?))
}

fn current_user_sid() -> Result<String, Box<dyn Error>> {
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;

        let result = (|| -> Result<String, Box<dyn Error>> {
            let mut size = 0u32;
            // 第一次调用只用来获取缓冲区大小
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut size);
            if size == 0 {
                return Err("GetTokenInformation returned an empty TOKEN_USER".into());
            }

            let mut buffer = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
            GetTokenInformation(
                token,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                size,
                &mut size,
            )?;

            let user = &*(buffer.as_ptr() as *const TOKEN_USER);
            let mut sid = windows::core::PWSTR::default();
            ConvertSidToStringSidW(user.User.Sid, &mut sid)?;
            let result = sid.to_string()?;
            LocalFree(Some(HLOCAL(sid.0 as _)));
            Ok(result)
        })();

        let _ = CloseHandle(token);
        result
    }
}

fn root_folder(service: &ITaskService) -> Result<ITaskFolder, Box<dyn Error>> {
    Ok(unsafe { service.GetFolder(&BSTR::from("\\"))? })
}

fn bstr_from_path(path: &Path) -> BSTR {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    BSTR::from_wide(&wide)
}

fn with_task_service<T>(
    action: impl FnOnce(&ITaskService) -> Result<T, Box<dyn Error>>,
) -> Result<T, Box<dyn Error>> {
    let _guard = ComGuard::new()?;
    let service: ITaskService =
        unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)? };
    let empty = VARIANT::default();
    unsafe {
        service.Connect(&empty, &empty, &empty, &empty)?;
    }
    action(&service)
}

struct ComGuard {
    uninitialized: bool,
}

impl ComGuard {
    fn new() -> Result<Self, Box<dyn Error>> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self {
                uninitialized: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                uninitialized: false,
            })
        } else {
            Err(format!("CoInitializeEx failed (HRESULT 0x{:08X})", hr.0 as u32).into())
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninitialized {
            unsafe { CoUninitialize() };
        }
    }
}
