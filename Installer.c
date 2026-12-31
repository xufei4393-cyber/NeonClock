#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>

#define IDR_APP  100
#define IDR_TODO 101

static const wchar_t *REG_KEY = L"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\NeonClock";
static void JoinPath(wchar_t *out, size_t cch, const wchar_t *dir, const wchar_t *name);

static void LogLine(const wchar_t *text)
{
    wchar_t temp[MAX_PATH], path[MAX_PATH];
    GetTempPathW(MAX_PATH, temp);
    JoinPath(path, MAX_PATH, temp, L"NeonClock-install.log");
    HANDLE f = CreateFileW(path, FILE_APPEND_DATA, 0, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (f == INVALID_HANDLE_VALUE) return;
    DWORD len = (DWORD)(wcslen(text) * sizeof(wchar_t));
    wchar_t line[512];
    swprintf(line, 512, L"%s\r\n", text);
    WriteFile(f, line, (DWORD)(wcslen(line) * sizeof(wchar_t)), &len, NULL);
    CloseHandle(f);
}

static void JoinPath(wchar_t *out, size_t cch, const wchar_t *dir, const wchar_t *name)
{
    swprintf(out, cch, L"%s\\%s", dir, name);
}

static BOOL WriteResource(int id, const wchar_t *path)
{
    HRSRC res = FindResourceW(NULL, MAKEINTRESOURCEW(id), MAKEINTRESOURCEW(10));
    if (!res) return FALSE;
    HGLOBAL data = LoadResource(NULL, res);
    if (!data) return FALSE;
    DWORD size = SizeofResource(NULL, res);
    const char *bytes = (const char *)LockResource(data);
    if (!bytes || !size) return FALSE;

    wchar_t tmp[MAX_PATH];
    swprintf(tmp, MAX_PATH, L"%s.tmp", path);
    HANDLE file = CreateFileW(tmp, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) return FALSE;
    DWORD written = 0;
    BOOL ok = WriteFile(file, bytes, size, &written, NULL) && written == size;
    CloseHandle(file);
    if (ok)
    {
        SetFileAttributesW(path, FILE_ATTRIBUTE_NORMAL);
        DeleteFileW(path);
        ok = MoveFileW(tmp, path);
    }
    if (!ok) DeleteFileW(tmp);
    return ok;
}

static BOOL WriteText(const wchar_t *path, const wchar_t *text)
{
    HANDLE file = CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) return FALSE;
    DWORD bytes = (DWORD)(wcslen(text) * sizeof(wchar_t));
    BOOL ok = WriteFile(file, text, bytes, (DWORD *)&bytes, NULL);
    CloseHandle(file);
    return ok;
}

static BOOL CreateShortcut(const wchar_t *target, const wchar_t *linkPath, const wchar_t *icon)
{
    IShellLinkW *link = NULL;
    IPersistFile *persist = NULL;
    HRESULT hr = CoCreateInstance(&CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER,
                                  &IID_IShellLinkW, (void **)&link);
    if (FAILED(hr)) return FALSE;
    hr = link->lpVtbl->SetPath(link, target);
    if (SUCCEEDED(hr)) hr = link->lpVtbl->SetIconLocation(link, icon, 0);
    if (SUCCEEDED(hr)) hr = link->lpVtbl->SetDescription(link, L"北京时间霓虹指针时钟");
    if (SUCCEEDED(hr)) hr = link->lpVtbl->QueryInterface(link, &IID_IPersistFile, (void **)&persist);
    if (SUCCEEDED(hr)) hr = persist->lpVtbl->Save(persist, linkPath, TRUE);
    if (persist) persist->lpVtbl->Release(persist);
    link->lpVtbl->Release(link);
    return SUCCEEDED(hr);
}

static void SetRegString(HKEY root, const wchar_t *name, const wchar_t *value)
{
    HKEY key;
    if (RegCreateKeyExW(root, REG_KEY, 0, NULL, 0, KEY_SET_VALUE, NULL, &key, NULL) == ERROR_SUCCESS)
    {
        RegSetValueExW(key, name, 0, REG_SZ, (const BYTE *)value, (DWORD)((wcslen(value) + 1) * sizeof(wchar_t)));
        RegCloseKey(key);
    }
}

static BOOL Install(BOOL silent)
{
    LogLine(L"install start");
    wchar_t localApp[MAX_PATH], desktop[MAX_PATH], startMenu[MAX_PATH], dir[MAX_PATH];
    if (FAILED(SHGetFolderPathW(NULL, CSIDL_LOCAL_APPDATA, NULL, 0, localApp))) return FALSE;
    if (FAILED(SHGetFolderPathW(NULL, CSIDL_DESKTOPDIRECTORY, NULL, 0, desktop))) return FALSE;
    if (FAILED(SHGetFolderPathW(NULL, CSIDL_PROGRAMS, NULL, 0, startMenu))) return FALSE;
    const wchar_t *testDir = _wgetenv(L"NEONCLOCK_INSTALL_DIR");
    BOOL testMode = testDir && *testDir;
    if (testMode) swprintf(dir, MAX_PATH, L"%s", testDir);
    else JoinPath(dir, MAX_PATH, localApp, L"NeonClock");
    CreateDirectoryW(dir, NULL);
    LogLine(L"directory ready");

    wchar_t app[MAX_PATH], todo[MAX_PATH], uninstall[MAX_PATH], desktopLink[MAX_PATH], menuLink[MAX_PATH], exe[MAX_PATH];
    JoinPath(app, MAX_PATH, dir, L"NeonClock.exe");
    JoinPath(todo, MAX_PATH, dir, L"待办.txt");
    JoinPath(uninstall, MAX_PATH, dir, L"Uninstall.bat");
    JoinPath(desktopLink, MAX_PATH, desktop, L"NeonClock.lnk");
    JoinPath(menuLink, MAX_PATH, startMenu, L"NeonClock.lnk");

    if (!WriteResource(IDR_APP, app)) { LogLine(L"write app failed"); return FALSE; }
    LogLine(L"app written");
    if (!PathFileExistsW(todo) && !WriteResource(IDR_TODO, todo)) { LogLine(L"write todo failed"); return FALSE; }
    LogLine(L"todo ready");

    const wchar_t *bat =
        L"@echo off\r\n"
        L"ping 127.0.0.1 -n 2 >nul\r\n"
        L"rmdir /s /q \"%~dp0\"\r\n";
    if (!WriteText(uninstall, bat)) { LogLine(L"write uninstall failed"); return FALSE; }
    LogLine(L"uninstall script written");

    if (!testMode)
    {
        HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
        BOOL shortcutOk = SUCCEEDED(hr)
            && CreateShortcut(app, desktopLink, app)
            && CreateShortcut(app, menuLink, app);
        if (SUCCEEDED(hr)) CoUninitialize();
        if (!shortcutOk) { LogLine(L"shortcut failed"); return FALSE; }
        LogLine(L"shortcuts ready");
    }

    GetModuleFileNameW(NULL, exe, MAX_PATH);
    wchar_t uninstallCmd[MAX_PATH * 2];
    swprintf(uninstallCmd, MAX_PATH * 2, L"\"%s\"", uninstall);
    SetRegString(HKEY_CURRENT_USER, L"DisplayName", L"NeonClock 北京时间时钟");
    SetRegString(HKEY_CURRENT_USER, L"DisplayVersion", L"1.0.0");
    SetRegString(HKEY_CURRENT_USER, L"Publisher", L"xufei4393-cyber");
    SetRegString(HKEY_CURRENT_USER, L"InstallLocation", dir);
    SetRegString(HKEY_CURRENT_USER, L"DisplayIcon", app);
    SetRegString(HKEY_CURRENT_USER, L"UninstallString", uninstallCmd);

    if (!silent)
    {
        MessageBoxW(NULL, L"NeonClock v1.0 安装完成。\n\n已在桌面和开始菜单创建快捷方式。",
                    L"安装完成", MB_OK | MB_ICONINFORMATION);
        ShellExecuteW(NULL, L"open", app, NULL, dir, SW_SHOWNORMAL);
    }
    return TRUE;
}

static BOOL Uninstall(void)
{
    wchar_t localApp[MAX_PATH], desktop[MAX_PATH], startMenu[MAX_PATH];
    SHGetFolderPathW(NULL, CSIDL_LOCAL_APPDATA, NULL, 0, localApp);
    SHGetFolderPathW(NULL, CSIDL_DESKTOPDIRECTORY, NULL, 0, desktop);
    SHGetFolderPathW(NULL, CSIDL_PROGRAMS, NULL, 0, startMenu);
    wchar_t dir[MAX_PATH], desktopLink[MAX_PATH], menuLink[MAX_PATH];
    JoinPath(dir, MAX_PATH, localApp, L"NeonClock");
    JoinPath(desktopLink, MAX_PATH, desktop, L"NeonClock.lnk");
    JoinPath(menuLink, MAX_PATH, startMenu, L"NeonClock.lnk");
    DeleteFileW(desktopLink);
    DeleteFileW(menuLink);
    RegDeleteTreeW(HKEY_CURRENT_USER, REG_KEY);
    ShellExecuteW(NULL, L"open", L"cmd.exe", L"/c ping 127.0.0.1 -n 2 >nul & rmdir /s /q \"%LOCALAPPDATA%\\NeonClock\"", NULL, SW_HIDE);
    return TRUE;
}

int WINAPI wWinMain(HINSTANCE inst, HINSTANCE prev, PWSTR cmd, int show)
{
    BOOL silent = cmd && wcsstr(cmd, L"--silent") != NULL;
    if (cmd && wcsstr(cmd, L"--uninstall") != NULL)
    {
        Uninstall();
        return 0;
    }
    if (!Install(silent))
    {
        MessageBoxW(NULL, L"安装失败：请确认安装目录可写。", L"NeonClock 安装程序", MB_OK | MB_ICONERROR);
        return 1;
    }
    if (silent)
    {
        wchar_t localApp[MAX_PATH], app[MAX_PATH];
        SHGetFolderPathW(NULL, CSIDL_LOCAL_APPDATA, NULL, 0, localApp);
        JoinPath(app, MAX_PATH, localApp, L"NeonClock\\NeonClock.exe");
        ShellExecuteW(NULL, L"open", app, NULL, NULL, SW_SHOWNORMAL);
    }
    return 0;
}
