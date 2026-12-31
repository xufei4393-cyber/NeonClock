#define UNICODE
#define _UNICODE
#include <windows.h>
#include <math.h>
#include <stdio.h>
#include <wchar.h>
#include <imm.h>
#include <mmsystem.h>

#define BG        RGB(6, 11, 20)
#define CYAN      RGB(0, 229, 255)
#define BLUE      RGB(64, 132, 255)
#define WHITE     RGB(240, 250, 255)
#define SOFT      RGB(150, 240, 255)
#define MUTED     RGB(130, 175, 200)
#define DIM       RGB(90, 170, 190)
#define WARN      RGB(255, 190, 90)
#define HALO_CYAN RGB(0, 60, 82)
#define HALO_BLUE RGB(22, 45, 110)

#define MIN_W 340
#define MIN_H 130
#define EDGE  10

#define IDM_TOPMOST 1
#define IDM_DESKTOP 2
#define IDM_MINI    3
#define IDM_EXIT    4
#define IDM_ADD     5
#define IDM_DEL     6
#define IDM_DONE    7

#define MAX_TODOS 100
#define MAX_TEXT  200
#define MAX_ALERTS 64
#define WM_NEXT_ALERT (WM_USER + 2)

typedef struct {
    int done;
    int hasDue;
    int dueHH, dueMM;
    wchar_t dueDate[16];   /* YYYY-MM-DD，空表示每天 */
    wchar_t time[32];      /* 原始时间描述 */
    wchar_t text[MAX_TEXT];
} Todo;

static HINSTANCE g_hInst;
static HWND g_hwnd;
static BOOL g_topMost = FALSE, g_desktopMax = FALSE, g_dragging = FALSE, g_resizing = FALSE;
static int g_resizeDir = 0, g_hoverBtn = -1, g_hoverAdd = -1, g_lastScale = -1;
static POINT g_dragOff, g_rsMouse, g_normalLoc;
static RECT g_rsLoc;
static SIZE g_rsSize, g_normalSize = { 960, 520 };
static RECT g_addBtn;
static RECT g_todoRects[MAX_TODOS];
static int g_todoRowsVisible;

static HFONT g_fDate, g_fLabel, g_fSmall, g_fNum, g_fBtn, g_fTodo, g_fClock;
static HBRUSH g_bgBrush, g_trackBrush, g_cyanBrush, g_whiteBrush, g_buttonBrush, g_buttonHotBrush;
static HPEN g_gridPen, g_cornerPen, g_borderPen, g_ringPen, g_innerPen;
static HPEN g_tickPen, g_majorPen, g_divPen, g_gripPen, g_btnPen, g_btnHotPen;
static HPEN g_hourHalo, g_hourCore, g_minHalo, g_minCore, g_secHalo, g_secCore;

/* v7：分层缓存底图 + 精准走时 */
static HDC g_baseDC;
static HBITMAP g_baseBmp, g_baseOld;
static int g_baseW, g_baseH, g_baseScale;
static HDC g_frameDC;
static HBITMAP g_frameBmp, g_frameOld;
static int g_frameW, g_frameH;
static RECT g_dialRect, g_rightRect;
static int g_lastSecKey = -1;

/* 待办数据 */
static Todo g_todos[MAX_TODOS];
static int g_todoCount;
static wchar_t g_todoPath[MAX_PATH], g_inputPath[MAX_PATH];
static FILETIME g_todoMtime;
static int g_todoMtimeValid;
static wchar_t g_alertKeys[MAX_ALERTS][180];
static int g_alertKeyCount;
static wchar_t g_lastAlertDate[16];
static wchar_t g_alertQueue[20][260];
static int g_alertHead, g_alertTail;
static HWND g_alertHwnd;

static void FreeBase(void);
static void FreeFrame(void);

static void MakeResources(void)
{
    g_bgBrush = CreateSolidBrush(BG);
    g_trackBrush = CreateSolidBrush(RGB(0, 45, 62));
    g_cyanBrush = CreateSolidBrush(CYAN);
    g_whiteBrush = CreateSolidBrush(WHITE);
    g_buttonBrush = CreateSolidBrush(RGB(10, 38, 54));
    g_buttonHotBrush = CreateSolidBrush(RGB(16, 65, 85));

    g_gridPen = CreatePen(PS_SOLID, 1, RGB(9, 27, 42));
    g_cornerPen = CreatePen(PS_SOLID, 2, RGB(0, 150, 180));
    g_borderPen = CreatePen(PS_SOLID, 1, RGB(0, 110, 140));
    g_ringPen = CreatePen(PS_SOLID, 2, CYAN);
    g_innerPen = CreatePen(PS_SOLID, 1, RGB(0, 60, 82));
    g_tickPen = CreatePen(PS_SOLID, 1, RGB(0, 90, 112));
    g_majorPen = CreatePen(PS_SOLID, 2, RGB(0, 200, 235));
    g_divPen = CreatePen(PS_SOLID, 1, RGB(0, 80, 105));
    g_gripPen = CreatePen(PS_SOLID, 2, RGB(0, 120, 150));
    g_btnPen = CreatePen(PS_SOLID, 1, RGB(0, 90, 115));
    g_btnHotPen = CreatePen(PS_SOLID, 1, CYAN);

    g_hourHalo = CreatePen(PS_SOLID, 16, HALO_BLUE);
    g_hourCore = CreatePen(PS_SOLID, 6, BLUE);
    g_minHalo = CreatePen(PS_SOLID, 14, HALO_CYAN);
    g_minCore = CreatePen(PS_SOLID, 5, WHITE);
    g_secHalo = CreatePen(PS_SOLID, 6, HALO_CYAN);
    g_secCore = CreatePen(PS_SOLID, 2, CYAN);
}

static void FreeResources(void)
{
    HFONT fs[7] = { g_fDate, g_fLabel, g_fSmall, g_fNum, g_fBtn, g_fTodo, g_fClock };
    for (int i = 0; i < 7; i++) if (fs[i]) DeleteObject(fs[i]);
    FreeBase();
    FreeFrame();
    HBRUSH bs[6] = { g_bgBrush, g_trackBrush, g_cyanBrush, g_whiteBrush, g_buttonBrush, g_buttonHotBrush };
    for (int i = 0; i < 6; i++) if (bs[i]) DeleteObject(bs[i]);
    HPEN ps[17] = { g_gridPen, g_cornerPen, g_borderPen, g_ringPen, g_innerPen,
                    g_tickPen, g_majorPen, g_divPen, g_gripPen, g_btnPen, g_btnHotPen,
                    g_hourHalo, g_hourCore, g_minHalo, g_minCore, g_secHalo, g_secCore };
    for (int i = 0; i < 17; i++) if (ps[i]) DeleteObject(ps[i]);
}

static HFONT MakeFont(int px, int bold, const wchar_t *face)
{
    return CreateFontW(-px, 0, 0, 0, bold ? FW_BOLD : FW_NORMAL, 0, 0, 0,
                       DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
                       CLEARTYPE_QUALITY, DEFAULT_PITCH, face);
}

static int GetScale10(void)
{
    RECT rc; GetClientRect(g_hwnd, &rc);
    double s = (rc.right - rc.left) / 780.0;
    double h = (rc.bottom - rc.top) / 400.0;
    if (h < s) s = h;
    if (s < 0.46) s = 0.46;
    if (s > 3.2) s = 3.2;
    return (int)(s * 10.0 + 0.5);
}

static void EnsureFonts(void)
{
    int sc = GetScale10();
    if (sc == g_lastScale) return;
    g_lastScale = sc;
    float s = sc / 10.0f;
    HFONT fs[7] = { g_fDate, g_fLabel, g_fSmall, g_fNum, g_fBtn, g_fTodo, g_fClock };
    for (int i = 0; i < 7; i++) if (fs[i]) DeleteObject(fs[i]);
    g_fDate  = MakeFont((int)(23 * s), 0, L"Microsoft YaHei");
    g_fLabel = MakeFont((int)(15 * s), 1, L"Microsoft YaHei");
    g_fSmall = MakeFont((int)(13 * s), 0, L"Microsoft YaHei");
    g_fNum   = MakeFont((int)(16 * s), 1, L"Consolas");
    g_fTodo  = MakeFont((int)(14 * s), 0, L"Microsoft YaHei");
    g_fClock = MakeFont((int)(24 * s), 1, L"Consolas");
    float bs = s < 1.6f ? s : 1.6f;
    int bpx = (int)(13 * bs); if (bpx < 11) bpx = 11;
    g_fBtn   = MakeFont(bpx, 0, L"Microsoft YaHei");
}

static float ScaleF(void) { return g_lastScale / 10.0f; }

static void GetBeijingTime(SYSTEMTIME *st)
{
    SYSTEMTIME utc;
    FILETIME ft;
    ULARGE_INTEGER u;
    GetSystemTime(&utc);
    SystemTimeToFileTime(&utc, &ft);
    u.LowPart = ft.dwLowDateTime; u.HighPart = ft.dwHighDateTime;
    u.QuadPart += (ULONGLONG)8 * 3600 * 10000000ULL;
    ft.dwLowDateTime = u.LowPart; ft.dwHighDateTime = u.HighPart;
    FileTimeToSystemTime(&ft, st);
}

static void Line(HDC hdc, double x1, double y1, double x2, double y2, HPEN pen)
{
    HPEN old = (HPEN)SelectObject(hdc, pen);
    MoveToEx(hdc, (int)(x1 + 0.5), (int)(y1 + 0.5), NULL);
    LineTo(hdc, (int)(x2 + 0.5), (int)(y2 + 0.5));
    SelectObject(hdc, old);
}

static void DrawTextAt(HDC hdc, const wchar_t *txt, HFONT font, COLORREF color,
                       int x, int y, int w, int h, UINT flags)
{
    HFONT old = (HFONT)SelectObject(hdc, font);
    SetTextColor(hdc, color);
    RECT r = { x, y, x + w, y + h };
    DrawTextW(hdc, txt, -1, &r, flags | DT_NOPREFIX | DT_END_ELLIPSIS);
    SelectObject(hdc, old);
}

static void TrimW(wchar_t *s)
{
    int n = (int)wcslen(s);
    int a = 0, b = n - 1;
    while (a <= b && (s[a] == L' ' || s[a] == L'\t')) a++;
    while (b >= a && (s[b] == L' ' || s[b] == L'\t' || s[b] == L'\r' || s[b] == L'\n')) b--;
    if (a > b) { s[0] = 0; return; }
    if (a > 0) memmove(s, s + a, (b - a + 1) * sizeof(wchar_t));
    s[b - a + 1] = 0;
}

static int IsDigitW(wchar_t c) { return c >= L'0' && c <= L'9'; }

static void ParseDue(const wchar_t *spec, Todo *t)
{
    t->hasDue = 0; t->dueHH = t->dueMM = -1; t->dueDate[0] = 0;
    wcsncpy(t->time, spec, 31); t->time[31] = 0;
    TrimW(t->time);
    if (!t->time[0] || wcscmp(t->time, L"-") == 0) return;

    int len = (int)wcslen(t->time);
    if (len == 16 && t->time[4] == L'-' && t->time[7] == L'-' && t->time[10] == L' ' && t->time[13] == L':')
    {
        int ok = 1;
        for (int i = 0; i < 16; i++)
            if (i != 4 && i != 7 && i != 10 && i != 13 && !IsDigitW(t->time[i])) { ok = 0; break; }
        if (ok)
        {
            wcsncpy(t->dueDate, t->time, 10); t->dueDate[10] = 0;
            t->dueHH = (t->time[11] - L'0') * 10 + (t->time[12] - L'0');
            t->dueMM = (t->time[14] - L'0') * 10 + (t->time[15] - L'0');
            if (t->dueHH <= 23 && t->dueMM <= 59) t->hasDue = 1;
        }
    }
    else if (len == 5 && t->time[2] == L':')
    {
        if (IsDigitW(t->time[0]) && IsDigitW(t->time[1]) && IsDigitW(t->time[3]) && IsDigitW(t->time[4]))
        {
            t->dueHH = (t->time[0] - L'0') * 10 + (t->time[1] - L'0');
            t->dueMM = (t->time[3] - L'0') * 10 + (t->time[4] - L'0');
            if (t->dueHH <= 23 && t->dueMM <= 59) t->hasDue = 1;
        }
    }
    if (!t->hasDue) { t->dueDate[0] = 0; t->dueHH = t->dueMM = -1; }
}

static void InitPaths(void)
{
    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(NULL, exe, MAX_PATH);
    wchar_t *slash = wcsrchr(exe, L'\\');
    if (slash) *slash = 0;
    swprintf(g_todoPath, MAX_PATH, L"%s\\待办.txt", exe);
    swprintf(g_inputPath, MAX_PATH, L"%s\\待办-input.tmp", exe);
}

static void ParseTodoLine(wchar_t *line)
{
    TrimW(line);
    if (!line[0] || line[0] == L'#') return;
    if (g_todoCount >= MAX_TODOS) return;
    Todo t;
    memset(&t, 0, sizeof(t));
    if (line[0] == L'[' && (line[1] == L' ' || line[1] == L'x' || line[1] == L'X') && line[2] == L']')
    {
        t.done = (line[1] == L'x' || line[1] == L'X');
        memmove(line, line + 3, (wcslen(line + 3) + 1) * sizeof(wchar_t));
    }
    TrimW(line);
    wchar_t *bar = wcschr(line, L'|');
    wchar_t spec[40] = L"-";
    wchar_t *content;
    if (bar)
    {
        *bar = 0;
        wcsncpy(spec, line, 39); spec[39] = 0;
        content = bar + 1;
    }
    else
    {
        /* 兼容 "14:30 内容" 或 "2026-12-31 14:30 内容" */
        if (((wcslen(line) >= 5 && line[2] == L':' && IsDigitW(line[0]) && IsDigitW(line[1]) &&
              IsDigitW(line[3]) && IsDigitW(line[4]))))
        {
            wcsncpy(spec, line, 5); spec[5] = 0;
            content = line + 5;
        }
        else if (wcslen(line) >= 16 && line[4] == L'-' && line[7] == L'-' && line[10] == L' ' && line[13] == L':')
        {
            wcsncpy(spec, line, 16); spec[16] = 0;
            content = line + 16;
        }
        else { content = line; spec[0] = L'-'; spec[1] = 0; }
    }
    TrimW(content);
    if (!content[0]) return;
    ParseDue(spec, &t);
    wcsncpy(t.text, content, MAX_TEXT - 1); t.text[MAX_TEXT - 1] = 0;
    g_todos[g_todoCount++] = t;
}

static void LoadTodos(void)
{
    WIN32_FILE_ATTRIBUTE_DATA fa;
    if (!GetFileAttributesExW(g_todoPath, GetFileExInfoStandard, &fa))
    {
        g_todoCount = 0;
        g_todoMtimeValid = 0;
        return;
    }
    if (g_todoMtimeValid &&
        g_todoMtime.dwLowDateTime == fa.ftLastWriteTime.dwLowDateTime &&
        g_todoMtime.dwHighDateTime == fa.ftLastWriteTime.dwHighDateTime) return;
    g_todoMtime = fa.ftLastWriteTime;
    g_todoMtimeValid = 1;
    g_todoCount = 0;

    HANDLE h = CreateFileW(g_todoPath, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
                           NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) return;
    DWORD sz = GetFileSize(h, NULL);
    if (sz > 0 && sz < 200000)
    {
        char *buf = (char *)malloc(sz + 4);
        DWORD rd = 0;
        if (buf && ReadFile(h, buf, sz, &rd, NULL))
        {
            int skip = (rd >= 3 && (unsigned char)buf[0] == 0xEF &&
                        (unsigned char)buf[1] == 0xBB && (unsigned char)buf[2] == 0xBF) ? 3 : 0;
            int wlen = MultiByteToWideChar(CP_UTF8, 0, buf + skip, (int)rd - skip, NULL, 0);
            if (wlen > 0)
            {
                wchar_t *wb = (wchar_t *)malloc((wlen + 4) * sizeof(wchar_t));
                if (wb)
                {
                    MultiByteToWideChar(CP_UTF8, 0, buf + skip, (int)rd - skip, wb, wlen);
                    wb[wlen] = 0;
                    wchar_t *p = wb, *start = wb;
                    while (*p)
                    {
                        if (*p == L'\n')
                        {
                            *p = 0;
                            ParseTodoLine(start);
                            start = p + 1;
                        }
                        p++;
                    }
                    if (*start) ParseTodoLine(start);
                    free(wb);
                }
            }
            free(buf);
        }
        else if (buf) free(buf);
    }
    CloseHandle(h);
}

static void SaveTodos(void)
{
    char buf[32000];
    int pos = 0;
    for (int i = 0; i < g_todoCount; i++)
    {
        wchar_t line[MAX_TEXT + 64];
        swprintf(line, MAX_TEXT + 64, L"[%s]%s|%s\r\n",
                 g_todos[i].done ? L"x" : L" ",
                 g_todos[i].hasDue ? g_todos[i].time : L"-",
                 g_todos[i].text);
        int n = WideCharToMultiByte(CP_UTF8, 0, line, -1, buf + pos, 32000 - pos - 1, NULL, NULL);
        if (n <= 0) break;
        pos += n - 1;
        if (pos >= 31900) break;
    }
    HANDLE h = CreateFileW(g_todoPath, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) return;
    DWORD wr = 0;
    WriteFile(h, buf, pos, &wr, NULL);
    CloseHandle(h);
    WIN32_FILE_ATTRIBUTE_DATA fa;
    if (GetFileAttributesExW(g_todoPath, GetFileExInfoStandard, &fa))
    {
        g_todoMtime = fa.ftLastWriteTime;
        g_todoMtimeValid = 1;
    }
}

static void EnqueueAlert(const wchar_t *msg)
{
    if (g_alertTail - g_alertHead >= 20) return;
    wcsncpy(g_alertQueue[g_alertTail % 20], msg, 259);
    g_alertQueue[g_alertTail % 20][259] = 0;
    g_alertTail++;
    if (!g_alertHwnd) PostMessageW(g_hwnd, WM_NEXT_ALERT, 0, 0);
}

static void CheckReminders(SYSTEMTIME *st)
{
    wchar_t today[16], nowSpec[8];
    swprintf(today, 16, L"%04d-%02d-%02d", st->wYear, st->wMonth, st->wDay);
    swprintf(nowSpec, 8, L"%02d:%02d", st->wHour, st->wMinute);
    if (wcscmp(g_lastAlertDate, today) != 0)
    {
        wcsncpy(g_lastAlertDate, today, 15); g_lastAlertDate[15] = 0;
        g_alertKeyCount = 0;
    }
    int nowMin = st->wHour * 60 + st->wMinute;
    for (int i = 0; i < g_todoCount; i++)
    {
        Todo *t = &g_todos[i];
        if (t->done || !t->hasDue) continue;
        if (t->dueDate[0] && wcscmp(t->dueDate, today) != 0) continue;
        int diff = nowMin - (t->dueHH * 60 + t->dueMM);
        if (diff < 0 || diff > 10) continue;
        wchar_t key[180];
        swprintf(key, 180, L"%s|%s|%s", today, nowSpec, t->text);
        int seen = 0;
        for (int k = 0; k < g_alertKeyCount; k++)
            if (wcscmp(g_alertKeys[k], key) == 0) { seen = 1; break; }
        if (seen) continue;
        if (g_alertKeyCount < MAX_ALERTS)
        {
            wcsncpy(g_alertKeys[g_alertKeyCount], key, 179);
            g_alertKeys[g_alertKeyCount][179] = 0;
            g_alertKeyCount++;
        }
        wchar_t msg[260];
        swprintf(msg, 260, L"%s  %s", t->time, t->text);
        EnqueueAlert(msg);
    }
}

/* 提醒弹窗 */
static HFONT g_afTitle, g_afBody, g_afBtn;

static LRESULT CALLBACK AlertProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    switch (msg)
    {
    case WM_CREATE:
        ImmAssociateContext(hwnd, NULL);
        g_afTitle = MakeFont(16, 1, L"Microsoft YaHei");
        g_afBody  = MakeFont(14, 0, L"Microsoft YaHei");
        g_afBtn   = MakeFont(13, 0, L"Microsoft YaHei");
        SetTimer(hwnd, 1, 60000, NULL);
        return 0;
    case WM_TIMER:
        DestroyWindow(hwnd);
        return 0;
    case WM_PAINT:
    {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        RECT r; GetClientRect(hwnd, &r);
        HBRUSH bg = CreateSolidBrush(BG);
        FillRect(hdc, &r, bg); DeleteObject(bg);
        HBRUSH oldFill = (HBRUSH)SelectObject(hdc, GetStockObject(NULL_BRUSH));
        HPEN oldPen = (HPEN)SelectObject(hdc, g_cornerPen);
        RoundRect(hdc, 1, 1, r.right - 2, r.bottom - 2, 24, 24);
        SelectObject(hdc, oldPen);
        SelectObject(hdc, oldFill);
        SetBkMode(hdc, TRANSPARENT);
        DrawTextAt(hdc, L"待办提醒", g_afTitle, CYAN, 24, 16, 220, 26, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        const wchar_t *body = (const wchar_t *)GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if (body) DrawTextAt(hdc, body, g_afBody, WHITE, 24, 50, r.right - 48, 64, DT_LEFT | DT_TOP | DT_WORDBREAK);
        RECT br = { r.right - 110, r.bottom - 42, r.right - 24, r.bottom - 12 };
        HBRUSH oldBr = (HBRUSH)SelectObject(hdc, g_buttonHotBrush);
        oldPen = (HPEN)SelectObject(hdc, g_btnHotPen);
        RoundRect(hdc, br.left, br.top, br.right, br.bottom, 8, 8);
        SelectObject(hdc, oldBr); SelectObject(hdc, oldPen);
        DrawTextAt(hdc, L"知道了", g_afBtn, WHITE, br.left, br.top, br.right - br.left, br.bottom - br.top,
                   DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        EndPaint(hwnd, &ps);
        return 0;
    }
    case WM_LBUTTONDOWN:
    case WM_KEYDOWN:
        DestroyWindow(hwnd);
        return 0;
    case WM_DESTROY:
        KillTimer(hwnd, 1);
        if (g_afTitle) { DeleteObject(g_afTitle); g_afTitle = NULL; }
        if (g_afBody)  { DeleteObject(g_afBody);  g_afBody = NULL; }
        if (g_afBtn)   { DeleteObject(g_afBtn);   g_afBtn = NULL; }
        g_alertHwnd = NULL;
        PostMessageW(g_hwnd, WM_NEXT_ALERT, 0, 0);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static void ShowNextAlert(void)
{
    if (g_alertHwnd || g_alertHead >= g_alertTail) return;
    const wchar_t *msg = g_alertQueue[g_alertHead++];
    PlaySoundW(L"SystemExclamation", NULL, SND_ALIAS | SND_ASYNC | SND_NODEFAULT);
    RECT work; SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
    int x = work.right - 520, y = work.bottom - 200;
    g_alertHwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, L"NeonClockAlert", L"待办提醒",
                                  WS_POPUP | WS_VISIBLE, x, y, 500, 160, NULL, NULL, g_hInst, NULL);
    if (g_alertHwnd)
    {
        SetWindowLongPtrW(g_alertHwnd, GWLP_USERDATA, (LONG_PTR)msg);
        SetWindowPos(g_alertHwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }
}

static void GetButtons(int W, int H, RECT b[3])
{
    float s = ScaleF();
    int bw = (int)(62 * (s < 2.2f ? s : 2.2f)); if (bw < 44) bw = 44;
    int bh = (int)(28 * (s < 2.0f ? s : 2.0f)); if (bh < 22) bh = 22;
    int gap = (int)(8 * (s < 1.8f ? s : 1.8f)); if (gap < 5) gap = 5;
    int right = W - (int)(22 * (s < 1.8f ? s : 1.8f)); if (W - right < 12) right = W - 12;
    int top = (int)(18 * (s < 1.8f ? s : 1.8f)); if (top < 8) top = 8;
    b[2].left = right - bw; b[2].right = right; b[2].top = top; b[2].bottom = top + bh;
    b[1].left = b[2].left - gap - bw; b[1].right = b[1].left + bw; b[1].top = top; b[1].bottom = top + bh;
    b[0].left = b[1].left - gap - bw; b[0].right = b[0].left + bw; b[0].top = top; b[0].bottom = top + bh;
}

static int ButtonAt(int x, int y)
{
    RECT rc; GetClientRect(g_hwnd, &rc);
    RECT b[3]; GetButtons(rc.right, rc.bottom, b);
    for (int i = 0; i < 3; i++)
        if (x >= b[i].left && x < b[i].right && y >= b[i].top && y < b[i].bottom) return i;
    return -1;
}

static int HitResize(int x, int y)
{
    RECT rc; GetClientRect(g_hwnd, &rc);
    int W = rc.right, H = rc.bottom;
    BOOL l = x <= EDGE, r = x >= W - EDGE, t = y <= EDGE, b = y >= H - EDGE;
    if (l && t) return 5;
    if (r && t) return 6;
    if (l && b) return 7;
    if (r && b) return 8;
    if (l) return 1;
    if (r) return 2;
    if (t) return 3;
    if (b) return 4;
    return 0;
}

static int TodoRowAt(int x, int y)
{
    for (int i = 0; i < g_todoRowsVisible && i < g_todoCount; i++)
        if (x >= g_todoRects[i].left && x < g_todoRects[i].right &&
            y >= g_todoRects[i].top && y < g_todoRects[i].bottom) return i;
    return -1;
}

static void ApplyRegion(int W, int H)
{
    HRGN rgn = CreateRoundRectRgn(0, 0, W + 1, H + 1, 40, 40);
    SetWindowRgn(g_hwnd, rgn, TRUE);
}

static void ToggleDesktop(void)
{
    RECT work; SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
    if (g_desktopMax)
    {
        MoveWindow(g_hwnd, g_normalLoc.x, g_normalLoc.y, g_normalSize.cx, g_normalSize.cy, TRUE);
        g_desktopMax = FALSE;
    }
    else
    {
        RECT cur; GetWindowRect(g_hwnd, &cur);
        g_normalSize.cx = cur.right - cur.left;
        g_normalSize.cy = cur.bottom - cur.top;
        g_normalLoc.x = cur.left; g_normalLoc.y = cur.top;
        MoveWindow(g_hwnd, work.left, work.top, work.right - work.left, work.bottom - work.top, TRUE);
        g_desktopMax = TRUE;
    }
}

static void ToggleMini(void)
{
    RECT cur; GetWindowRect(g_hwnd, &cur);
    if (g_desktopMax)
    {
        g_desktopMax = FALSE;
        g_normalSize.cx = MIN_W; g_normalSize.cy = MIN_H;
        MoveWindow(g_hwnd, cur.left, cur.top, MIN_W, MIN_H, TRUE);
    }
    else if (cur.right - cur.left > 520 && cur.bottom - cur.top > 220)
    {
        g_normalSize.cx = cur.right - cur.left;
        g_normalSize.cy = cur.bottom - cur.top;
        g_normalLoc.x = cur.left; g_normalLoc.y = cur.top;
        MoveWindow(g_hwnd, cur.left, cur.top, MIN_W, MIN_H, TRUE);
    }
    else
    {
        MoveWindow(g_hwnd, g_normalLoc.x, g_normalLoc.y, g_normalSize.cx, g_normalSize.cy, TRUE);
    }
}

/* ================= v7 绘制：底图缓存 + 只刷动态区域，彻底无闪烁 ================= */
#define PI_D 3.14159265358979

static void ComputeLayout(int W, int H, double *pcx, double *pcy, double *pr)
{
    double cx = W * 0.27, cy = H * 0.56;
    double r = W * 0.19; if (H * 0.35 < r) r = H * 0.35;
    if (pcx) *pcx = cx;
    if (pcy) *pcy = cy;
    if (pr) *pr = r;
    g_dialRect.left   = (int)(cx - r * 1.24) - 2;
    g_dialRect.top    = (int)(cy - r * 1.24) - 2;
    g_dialRect.right  = (int)(cx + r * 1.24) + 2;
    g_dialRect.bottom = (int)(cy + r * 1.24) + 2;
    if (g_dialRect.left < 0) g_dialRect.left = 0;
    if (g_dialRect.top < 0) g_dialRect.top = 0;
    if (g_dialRect.right > W) g_dialRect.right = W;
    if (g_dialRect.bottom > H) g_dialRect.bottom = H;
    g_rightRect.left = (int)(W * 0.50) - 24;
    if (g_rightRect.left < 0) g_rightRect.left = 0;
    g_rightRect.top = (int)(H * 0.135);
    g_rightRect.right = W;
    g_rightRect.bottom = H;
}

static void FillCircle(HDC hdc, double cx, double cy, double r, COLORREF col)
{
    if (r < 0.5) return;
    HBRUSH br = CreateSolidBrush(col);
    HBRUSH old = (HBRUSH)SelectObject(hdc, br);
    HPEN oldp = (HPEN)SelectObject(hdc, GetStockObject(NULL_PEN));
    Ellipse(hdc, (int)(cx - r), (int)(cy - r), (int)(cx + r), (int)(cy + r));
    SelectObject(hdc, oldp);
    SelectObject(hdc, old);
    DeleteObject(br);
}

static COLORREF MixColor(COLORREF a, COLORREF b, double t)
{
    int r = (int)(GetRValue(a) + (GetRValue(b) - GetRValue(a)) * t);
    int g = (int)(GetGValue(a) + (GetGValue(b) - GetGValue(a)) * t);
    int bl = (int)(GetBValue(a) + (GetBValue(b) - GetBValue(a)) * t);
    return RGB(r, g, bl);
}

/* 表盘静态部分：只画一次进底图 */
static void RenderDialFace(HDC hdc, double cx, double cy, double r, float s, int compact)
{
    /* 外圈光晕与多层表圈 */
    FillCircle(hdc, cx, cy, r * 1.085, RGB(0, 36, 52));
    FillCircle(hdc, cx, cy, r * 1.050, RGB(0, 92, 118));
    FillCircle(hdc, cx, cy, r * 1.030, RGB(0, 180, 212));
    FillCircle(hdc, cx, cy, r * 1.010, RGB(16, 46, 68));
    FillCircle(hdc, cx, cy, r * 0.975, RGB(0, 210, 240));
    FillCircle(hdc, cx, cy, r * 0.962, RGB(5, 12, 22));

    /* 表盘径向渐变（外亮内深） */
    int steps = 30;
    for (int i = 0; i < steps; i++)
    {
        double t = (double)i / (steps - 1);
        double rr = r * 0.955 * (1.0 - t * 0.985);
        COLORREF c = MixColor(RGB(14, 34, 56), RGB(4, 9, 17), t);
        FillCircle(hdc, cx, cy, rr, c);
    }

    /* 同心装饰环 */
    HPEN old = (HPEN)SelectObject(hdc, g_innerPen);
    HBRUSH oldBr = (HBRUSH)SelectObject(hdc, GetStockObject(NULL_BRUSH));
    Ellipse(hdc, (int)(cx - r * 0.86), (int)(cy - r * 0.86), (int)(cx + r * 0.86), (int)(cy + r * 0.86));
    Ellipse(hdc, (int)(cx - r * 0.595), (int)(cy - r * 0.595), (int)(cx + r * 0.595), (int)(cy + r * 0.595));
    SelectObject(hdc, old); SelectObject(hdc, oldBr);

    /* 内圈 12 个小光点 */
    for (int i = 0; i < 12; i++)
    {
        double a = (i * 30 - 90) * PI_D / 180.0;
        FillCircle(hdc, cx + cos(a) * r * 0.565, cy + sin(a) * r * 0.565, r * 0.012 + 0.8, RGB(0, 110, 138));
    }

    /* 小时块状刻度 */
    int hw = (int)(r * 0.030); if (hw < 2) hw = 2;
    HPEN hpen = CreatePen(PS_SOLID, hw, RGB(0, 140, 170));
    old = (HPEN)SelectObject(hdc, hpen);
    for (int i = 0; i < 12; i++)
    {
        double a = (i * 30 - 90) * PI_D / 180.0;
        double ca = cos(a), sa = sin(a);
        MoveToEx(hdc, (int)(cx + ca * r * 0.930 + 0.5), (int)(cy + sa * r * 0.930 + 0.5), NULL);
        LineTo(hdc, (int)(cx + ca * r * 0.902 + 0.5), (int)(cy + sa * r * 0.902 + 0.5));
    }
    SelectObject(hdc, old); DeleteObject(hpen);

    /* 分钟刻度：每 5 分钟加粗加长 */
    for (int i = 0; i < 60; i++)
    {
        if (i % 5 == 0) continue;
        double a = (i * 6.0 - 90.0) * PI_D / 180.0;
        double ca = cos(a), sa = sin(a);
        HPEN p = CreatePen(PS_SOLID, r > 120 ? 2 : 1, RGB(0, 108, 132));
        HPEN o = (HPEN)SelectObject(hdc, p);
        MoveToEx(hdc, (int)(cx + ca * r * 0.905 + 0.5), (int)(cy + sa * r * 0.905 + 0.5), NULL);
        LineTo(hdc, (int)(cx + ca * r * 0.868 + 0.5), (int)(cy + sa * r * 0.868 + 0.5));
        SelectObject(hdc, o); DeleteObject(p);
    }
    int mw = (int)(r * 0.014); if (mw < 2) mw = 2;
    HPEN mpen = CreatePen(PS_SOLID, mw, RGB(0, 220, 245));
    old = (HPEN)SelectObject(hdc, mpen);
    for (int i = 0; i < 12; i++)
    {
        double a = (i * 30 - 90) * PI_D / 180.0;
        double ca = cos(a), sa = sin(a);
        double r1 = r * 0.862, r2 = r * 0.925;
        MoveToEx(hdc, (int)(cx + ca * r1 + 0.5), (int)(cy + sa * r1 + 0.5), NULL);
        LineTo(hdc, (int)(cx + ca * r2 + 0.5), (int)(cy + sa * r2 + 0.5));
    }
    SelectObject(hdc, old); DeleteObject(mpen);

    /* 1-12 刻度数字（迷你模式只留 12/3/6/9） */
    double numR = r * 0.705, box = r * 0.26;
    for (int i = 1; i <= 12; i++)
    {
        if (compact && !(i == 3 || i == 6 || i == 9 || i == 12)) continue;
        wchar_t num[4];
        swprintf(num, 4, L"%d", i);
        double a = (i * 30 - 90) * PI_D / 180.0;
        double nx = cx + cos(a) * numR, ny = cy + sin(a) * numR;
        int major = (i % 3 == 0);
        DrawTextAt(hdc, num, g_fNum, major ? RGB(235, 252, 255) : RGB(130, 215, 235),
                   (int)(nx - box / 2), (int)(ny - box / 2), (int)box, (int)box,
                   DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }

}

static void DrawBaseTop(HDC hdc, int W, int H, float s)
{
    float m = 10 * s; if (m < 8) m = 8;
    float len = 22 * s; if (len < 14) len = 14;
    Line(hdc, m, m + len, m, m, g_cornerPen); Line(hdc, m, m, m + len, m, g_cornerPen);
    Line(hdc, W - m - len, m, W - m, m, g_cornerPen); Line(hdc, W - m, m, W - m, m + len, g_cornerPen);
    Line(hdc, m, H - m - len, m, H - m, g_cornerPen); Line(hdc, m, H - m, m + len, H - m, g_cornerPen);
    Line(hdc, W - m - len, H - m, W - m, H - m, g_cornerPen); Line(hdc, W - m, H - m - len, W - m, H - m, g_cornerPen);

    HPEN oldPen = (HPEN)SelectObject(hdc, g_borderPen);
    HBRUSH oldBr = (HBRUSH)SelectObject(hdc, GetStockObject(NULL_BRUSH));
    RoundRect(hdc, 1, 1, W - 2, H - 2, 40, 40);
    SelectObject(hdc, oldPen);
    float gx = W - m - 26 * s, gy = H - m - 20 * s;
    for (int i = 0; i < 3; i++)
    {
        float off = i * 6 * s;
        Line(hdc, gx + off, gy + 14 * s, gx + 14 * s + off, gy, g_gripPen);
    }

    RECT b[3]; GetButtons(W, H, b);
    const wchar_t *labels[3] = { L"迷你", L"最小化", L"关闭" };
    for (int i = 0; i < 3; i++)
    {
        HBRUSH oldB = (HBRUSH)SelectObject(hdc, g_buttonBrush);
        oldPen = (HPEN)SelectObject(hdc, g_btnPen);
        RoundRect(hdc, b[i].left, b[i].top, b[i].right, b[i].bottom, 12, 12);
        SelectObject(hdc, oldB); SelectObject(hdc, oldPen);
        DrawTextAt(hdc, labels[i], g_fBtn, SOFT,
                   b[i].left, b[i].top, b[i].right - b[i].left, b[i].bottom - b[i].top,
                   DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }

    float margin = 30 * s; if (margin < 16) margin = 16;
    int dot = (int)(14 * s); if (dot < 8) dot = 8;
    int dx = (int)margin, dy = (int)(margin * 0.85f);
    HBRUSH oldB = (HBRUSH)SelectObject(hdc, g_trackBrush);
    Ellipse(hdc, dx - 5, dy - 5, dx + dot + 5, dy + dot + 5);
    SelectObject(hdc, oldB);
    oldB = (HBRUSH)SelectObject(hdc, g_cyanBrush);
    Ellipse(hdc, dx, dy, dx + dot, dy + dot);
    SelectObject(hdc, oldB);
    oldB = (HBRUSH)SelectObject(hdc, g_whiteBrush);
    Ellipse(hdc, dx + dot / 3, dy + dot / 3, dx + dot * 2 / 3, dy + dot * 2 / 3);
    SelectObject(hdc, oldB);
    DrawTextAt(hdc, L"北京时间", g_fLabel, SOFT, (int)(margin + 24 * s), (int)(margin * 0.72f),
               (int)(180 * s), (int)(24 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    Line(hdc, margin, margin * 1.65f, margin + 180 * s, margin * 1.65f, g_divPen);
    SelectObject(hdc, oldBr);
}

static void RenderBase(HDC hdc, int W, int H)
{
    float s = ScaleF();
    SetBkMode(hdc, TRANSPARENT);
    RECT cr = { 0, 0, W, H };
    HBRUSH bg = CreateSolidBrush(BG);
    FillRect(hdc, &cr, bg);
    DeleteObject(bg);

    int grid = (int)(64 * s); if (grid < 40) grid = 40;
    for (int x = 0; x < W; x += grid) Line(hdc, x, 0, x, H, g_gridPen);
    for (int y = 0; y < H; y += grid) Line(hdc, 0, y, W, y, g_gridPen);

    DrawBaseTop(hdc, W, H, s);

    double cx, cy, r;
    ComputeLayout(W, H, &cx, &cy, &r);
    int compact = (W < 560 || H < 220);
    RenderDialFace(hdc, cx, cy, r, s, compact);

    /* 右栏静态：进度条轨道、分隔线、底部操作提示 */
    int rx = (int)(W * 0.50);
    float margin = 30 * s; if (margin < 16) margin = 16;
    int rw = W - (int)margin - rx;
    if (!compact)
    {
        float barY = H * 0.315f, barH = 4 * s; if (barH < 4) barH = 4;
        RECT tr = { rx, (int)barY, rx + rw, (int)(barY + barH) };
        FillRect(hdc, &tr, g_trackBrush);
        Line(hdc, rx, H * 0.35, rx + rw, H * 0.35, g_divPen);
        DrawTextAt(hdc, L"点待办可完成/取消 · 右键可删除 · 拖动移动/缩放 · 双击铺满",
                   g_fSmall, DIM, rx, (int)(H * 0.92), rw, (int)(26 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    }
}

static void FreeBase(void)
{
    if (g_baseDC)
    {
        SelectObject(g_baseDC, g_baseOld);
        DeleteDC(g_baseDC);
        g_baseDC = NULL;
    }
    if (g_baseBmp) { DeleteObject(g_baseBmp); g_baseBmp = NULL; }
    g_baseW = g_baseH = 0;
    g_baseScale = -1;
}

static void EnsureBase(int W, int H)
{
    if (W <= 0 || H <= 0) return;
    if (g_baseDC && g_baseW == W && g_baseH == H && g_baseScale == g_lastScale) return;
    FreeBase();
    HDC sdc = GetDC(NULL);
    g_baseDC = CreateCompatibleDC(sdc);
    g_baseBmp = CreateCompatibleBitmap(sdc, W, H);
    ReleaseDC(NULL, sdc);
    g_baseOld = (HBITMAP)SelectObject(g_baseDC, g_baseBmp);
    g_baseW = W; g_baseH = H; g_baseScale = g_lastScale;
    RenderBase(g_baseDC, W, H);
}

void FreeFrame(void)
{
    if (g_frameDC)
    {
        SelectObject(g_frameDC, g_frameOld);
        DeleteDC(g_frameDC);
        g_frameDC = NULL;
    }
    if (g_frameBmp) { DeleteObject(g_frameBmp); g_frameBmp = NULL; }
    g_frameW = g_frameH = 0;
}

static void EnsureFrame(int W, int H)
{
    if (W <= 0 || H <= 0) return;
    if (g_frameDC && g_frameW == W && g_frameH == H) return;
    FreeFrame();
    HDC sdc = GetDC(NULL);
    g_frameDC = CreateCompatibleDC(sdc);
    g_frameBmp = CreateCompatibleBitmap(sdc, W, H);
    ReleaseDC(NULL, sdc);
    g_frameOld = (HBITMAP)SelectObject(g_frameDC, g_frameBmp);
    g_frameW = W; g_frameH = H;
}

/* 指针：五边形剑形 + 光晕 + 高光 */
static void DrawSwordHand(HDC hdc, double cx, double cy, double deg, double len, double back,
                          double baseHalf, double backHalf, COLORREF fill, COLORREF edge,
                          COLORREF hi, COLORREF halo, double haloW, double hiW)
{
    double a = (deg - 90.0) * PI_D / 180.0;
    double dx = cos(a), dy = sin(a);
    double px = -dy, py = dx;

    HPEN hp = CreatePen(PS_SOLID, (int)haloW, halo);
    Line(hdc, cx - dx * back * 0.6, cy - dy * back * 0.6, cx + dx * len * 0.96, cy + dy * len * 0.96, hp);
    DeleteObject(hp);

    POINT p[5];
    double sh = len * 0.20;
    p[0].x = (int)(cx - dx * back + px * backHalf); p[0].y = (int)(cy - dy * back + py * backHalf);
    p[1].x = (int)(cx + dx * sh + px * baseHalf);   p[1].y = (int)(cy + dy * sh + py * baseHalf);
    p[2].x = (int)(cx + dx * len);                  p[2].y = (int)(cy + dy * len);
    p[3].x = (int)(cx + dx * sh - px * baseHalf);   p[3].y = (int)(cy + dy * sh - py * baseHalf);
    p[4].x = (int)(cx - dx * back - px * backHalf); p[4].y = (int)(cy - dy * back - py * backHalf);

    HBRUSH br = CreateSolidBrush(fill);
    HPEN ep = CreatePen(PS_SOLID, 1, edge);
    HBRUSH oldBr = (HBRUSH)SelectObject(hdc, br);
    HPEN oldPen = (HPEN)SelectObject(hdc, ep);
    Polygon(hdc, p, 5);
    SelectObject(hdc, oldBr); SelectObject(hdc, oldPen);
    DeleteObject(br); DeleteObject(ep);

    if (hiW > 0.5)
    {
        HPEN lp = CreatePen(PS_SOLID, (int)hiW, hi);
        Line(hdc, cx + dx * len * 0.08, cy + dy * len * 0.08, cx + dx * len * 0.84, cy + dy * len * 0.84, lp);
        DeleteObject(lp);
    }
}

static void DrawHands(HDC hdc, SYSTEMTIME *st, double cx, double cy, double r, float s)
{
    double sec = st->wSecond + st->wMilliseconds / 1000.0;
    double min = st->wMinute + sec / 60.0;
    double hour = (st->wHour % 12) + min / 60.0;

    /* 时针：蓝色剑形 */
    DrawSwordHand(hdc, cx, cy, hour * 30.0, r * 0.52, r * 0.11, r * 0.050, r * 0.038,
                  RGB(40, 110, 245), RGB(110, 170, 255), RGB(160, 205, 255), RGB(8, 30, 86),
                  r * 0.115, (int)(r * 0.014) > 1 ? (int)(r * 0.014) : 1);
    /* 分针：冰白剑形 */
    DrawSwordHand(hdc, cx, cy, min * 6.0, r * 0.78, r * 0.13, r * 0.036, r * 0.028,
                  RGB(228, 248, 255), RGB(0, 220, 245), RGB(255, 255, 255), RGB(0, 70, 96),
                  r * 0.085, (int)(r * 0.010) > 1 ? (int)(r * 0.010) : 1);

    /* 秒针：青色细针 + 尾部配重 */
    double a = (sec * 6.0 - 90.0) * PI_D / 180.0;
    double dx = cos(a), dy = sin(a);
    double back = r * 0.22, len = r * 0.88;
    HPEN sp = CreatePen(PS_SOLID, (int)(r * 0.045) > 2 ? (int)(r * 0.045) : 2, RGB(0, 62, 84));
    Line(hdc, cx - dx * back, cy - dy * back, cx + dx * len, cy + dy * len, sp);
    DeleteObject(sp);
    sp = CreatePen(PS_SOLID, (int)(r * 0.016) > 2 ? (int)(r * 0.016) : 2, RGB(0, 235, 255));
    Line(hdc, cx - dx * back, cy - dy * back, cx + dx * len, cy + dy * len, sp);
    DeleteObject(sp);
    FillCircle(hdc, cx - dx * back, cy - dy * back, r * 0.058, RGB(0, 235, 255));
    FillCircle(hdc, cx - dx * back, cy - dy * back, r * 0.034, RGB(5, 12, 22));
    FillCircle(hdc, cx + dx * len, cy + dy * len, r * 0.022, RGB(180, 250, 255));

    /* 中心轴帽 */
    FillCircle(hdc, cx, cy, r * 0.082, RGB(8, 40, 110));
    FillCircle(hdc, cx, cy, r * 0.062, RGB(0, 190, 225));
    FillCircle(hdc, cx, cy, r * 0.042, RGB(8, 22, 40));
    FillCircle(hdc, cx, cy, r * 0.020, RGB(245, 253, 255));
}

/* 右栏动态内容：只在右栏区域被重绘时调用 */
static void DrawRightDynamic(HDC hdc, SYSTEMTIME *st, int W, int H, float s)
{
    const wchar_t *week[7] = { L"星期日", L"星期一", L"星期二", L"星期三", L"星期四", L"星期五", L"星期六" };
    wchar_t buf[128];

    if (W < 560 || H < 220)
    {
        swprintf(buf, 80, L"%02d:%02d:%02d", st->wHour, st->wMinute, st->wSecond);
        DrawTextAt(hdc, buf, g_fClock, CYAN, (int)(W * 0.52), (int)(H * 0.34),
                   (int)(W * 0.45), (int)(24 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        swprintf(buf, 80, L"%04d年%02d月%02d日 %s", st->wYear, st->wMonth, st->wDay, week[st->wDayOfWeek]);
        DrawTextAt(hdc, buf, g_fSmall, MUTED, (int)(W * 0.52), (int)(H * 0.60),
                   (int)(W * 0.45), (int)(24 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        g_todoRowsVisible = 0;
        g_addBtn.left = -1; g_addBtn.top = -1; g_addBtn.right = -1; g_addBtn.bottom = -1;
        return;
    }

    float margin = 30 * s; if (margin < 16) margin = 16;
    double total = st->wHour * 3600.0 + st->wMinute * 60.0 + st->wSecond + st->wMilliseconds / 1000.0;
    double pct = total / 86400.0 * 100.0;

    int rx = (int)(W * 0.50);
    int rw = W - (int)margin - rx;

    swprintf(buf, 128, L"%04d年%02d月%02d日  %s", st->wYear, st->wMonth, st->wDay, week[st->wDayOfWeek]);
    DrawTextAt(hdc, buf, g_fDate, WHITE, rx, (int)(H * 0.125), rw, (int)(34 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    swprintf(buf, 128, L"%02d:%02d:%02d", st->wHour, st->wMinute, st->wSecond);
    DrawTextAt(hdc, buf, g_fClock, CYAN, rx, (int)(H * 0.195), rw, (int)(30 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    swprintf(buf, 128, L"今日进度 %.1f%%  |  东8区", pct);
    DrawTextAt(hdc, buf, g_fSmall, MUTED, rx, (int)(H * 0.265), rw, (int)(22 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    /* 进度条填充（轨道在底图） */
    float barY = H * 0.315f, barH = 4 * s; if (barH < 4) barH = 4;
    RECT fr = { rx, (int)barY, (int)(rx + rw * (pct / 100.0)), (int)(barY + barH) };
    HBRUSH barBr = CreateSolidBrush(RGB(0, 175, 245));
    FillRect(hdc, &fr, barBr);
    DeleteObject(barBr);
    int tip = (int)(3 * s); if (tip < 2) tip = 2;
    RECT tipR = { fr.right - tip, fr.top, fr.right, fr.bottom };
    HBRUSH tipBr = CreateSolidBrush(RGB(160, 245, 255));
    FillRect(hdc, &tipR, tipBr);
    DeleteObject(tipBr);

    int pending = 0;
    for (int i = 0; i < g_todoCount; i++) if (!g_todos[i].done) pending++;
    swprintf(buf, 128, L"待办事项（%d）", pending);
    DrawTextAt(hdc, buf, g_fLabel, CYAN, rx, (int)(H * 0.365), (int)(200 * s), (int)(28 * s),
               DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    int addW = (int)(64 * s); if (addW < 48) addW = 48;
    int addH = (int)(26 * s); if (addH < 22) addH = 22;
    g_addBtn.left = rx + rw - addW;
    g_addBtn.right = rx + rw;
    g_addBtn.top = (int)(H * 0.365 + (28 * s - addH) / 2);
    g_addBtn.bottom = g_addBtn.top + addH;
    HBRUSH oldBr = (HBRUSH)SelectObject(hdc, g_hoverAdd ? g_buttonHotBrush : g_buttonBrush);
    HPEN oldPen = (HPEN)SelectObject(hdc, g_hoverAdd ? g_btnHotPen : g_btnPen);
    RoundRect(hdc, g_addBtn.left, g_addBtn.top, g_addBtn.right, g_addBtn.bottom, 8, 8);
    SelectObject(hdc, oldBr); SelectObject(hdc, oldPen);
    DrawTextAt(hdc, L"添加", g_fBtn, g_hoverAdd ? WHITE : SOFT,
               g_addBtn.left, g_addBtn.top, addW, addH, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    float rowY = H * 0.42f;
    float rowH = 42 * s; if (rowH < 30) rowH = 30; if (rowH > 90) rowH = 90;
    float bottomY = H * 0.90f;
    g_todoRowsVisible = 0;
    int nowMin = st->wHour * 60 + st->wMinute;
    for (int i = 0; i < g_todoCount; i++)
    {
        if (rowY + rowH > bottomY) break;
        RECT rr = { rx, (int)rowY, rx + rw, (int)(rowY + rowH) };
        g_todoRects[g_todoRowsVisible++] = rr;
        Line(hdc, rx, rowY, rx + rw, rowY, g_divPen);

        Todo *t = &g_todos[i];
        int box = (int)(16 * s); if (box < 11) box = 11;
        int bx = rx + 4, by = (int)(rowY + (rowH - box) / 2);
        HBRUSH old = (HBRUSH)SelectObject(hdc, t->done ? g_cyanBrush : (HBRUSH)GetStockObject(NULL_BRUSH));
        HPEN oldp = (HPEN)SelectObject(hdc, t->done ? g_btnHotPen : g_btnPen);
        Rectangle(hdc, bx, by, bx + box, by + box);
        SelectObject(hdc, old); SelectObject(hdc, oldp);
        if (t->done)
        {
            Line(hdc, bx + box * 0.25, by + box * 0.52, bx + box * 0.45, by + box * 0.75, g_secCore);
            Line(hdc, bx + box * 0.45, by + box * 0.75, bx + box * 0.78, by + box * 0.28, g_secCore);
        }

        int tx = bx + box + (int)(10 * s);
        int timeW = (int)(106 * s); if (timeW < 58) timeW = 58;
        int due = t->hasDue && !t->done && t->dueHH * 60 + t->dueMM <= nowMin &&
                  (!t->dueDate[0] || wcscmp(t->dueDate, L"0000-00-00") != 0);
        COLORREF tc = t->done ? DIM : (due ? WARN : CYAN);
        DrawTextAt(hdc, t->hasDue ? t->time : L"无提醒", g_fSmall, tc,
                   tx, (int)rowY, timeW, (int)rowH, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        DrawTextAt(hdc, t->text, g_fTodo, t->done ? DIM : WHITE,
                   tx + timeW + (int)(6 * s), (int)rowY,
                   rw - (tx - rx) - timeW - (int)(10 * s), (int)rowH,
                   DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        rowY += rowH;
    }
    if (g_todoCount == 0)
    {
        DrawTextAt(hdc, L"暂无待办，点「添加」新建，或直接编辑 待办.txt", g_fSmall, DIM,
                   rx, (int)(H * 0.435), rw, (int)(30 * s), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    }
    else if (g_todoRowsVisible < g_todoCount)
    {
        wchar_t more[64];
        swprintf(more, 64, L"另有 %d 项未显示（可编辑 待办.txt）", g_todoCount - g_todoRowsVisible);
        DrawTextAt(hdc, more, g_fSmall, DIM, rx, (int)(rowY + 6), rw, (int)(24 * s),
                   DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    }
}

static void OnPaint(HWND hwnd)
{
    PAINTSTRUCT ps;
    HDC hdc = BeginPaint(hwnd, &ps);
    RECT cr; GetClientRect(hwnd, &cr);
    int W = cr.right, H = cr.bottom;
    if (W <= 0 || H <= 0) { EndPaint(hwnd, &ps); return; }

    EnsureFonts();
    float s = ScaleF();
    ComputeLayout(W, H, NULL, NULL, NULL);
    EnsureBase(W, H);
    EnsureFrame(W, H);

    int x0 = ps.rcPaint.left, y0 = ps.rcPaint.top;
    int w = ps.rcPaint.right - x0, h = ps.rcPaint.bottom - y0;
    if (!g_baseDC || !g_frameDC) { EndPaint(hwnd, &ps); return; }

    /* 全帧在内存合成后一次性拷到屏幕，杜绝文字闪烁 */
    BitBlt(g_frameDC, 0, 0, W, H, g_baseDC, 0, 0, SRCCOPY);
    HDC dst = g_frameDC;
    SetBkMode(dst, TRANSPARENT);
    SYSTEMTIME st; GetBeijingTime(&st);
    RECT tmp;

    if (IntersectRect(&tmp, &ps.rcPaint, &g_dialRect))
    {
        double cx, cy, r;
        ComputeLayout(W, H, &cx, &cy, &r);
        DrawHands(dst, &st, cx, cy, r, s);
    }
    if (IntersectRect(&tmp, &ps.rcPaint, &g_rightRect))
        DrawRightDynamic(dst, &st, W, H, s);

    /* 顶部按钮悬停高亮（只在该按钮脏时补画） */
    RECT b[3]; GetButtons(W, H, b);
    const wchar_t *labels[3] = { L"迷你", L"最小化", L"关闭" };
    for (int i = 0; i < 3; i++)
    {
        if (g_hoverBtn == i && IntersectRect(&tmp, &ps.rcPaint, &b[i]))
        {
            HBRUSH oldBr = (HBRUSH)SelectObject(dst, g_buttonHotBrush);
            HPEN oldPen = (HPEN)SelectObject(dst, g_btnHotPen);
            RoundRect(dst, b[i].left, b[i].top, b[i].right, b[i].bottom, 12, 12);
            SelectObject(dst, oldBr); SelectObject(dst, oldPen);
            DrawTextAt(dst, labels[i], g_fBtn, WHITE,
                       b[i].left, b[i].top, b[i].right - b[i].left, b[i].bottom - b[i].top,
                       DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
    }
    if (w > 0 && h > 0)
        BitBlt(hdc, x0, y0, w, h, g_frameDC, x0, y0, SRCCOPY);
    EndPaint(hwnd, &ps);
}

/* 独立输入helper：隔离搜狗输入法注入，深色霓虹风格与主时钟一致 */
#define ID_ED_CONTENT 100
#define ID_ED_TIME    101

static HWND g_edContent, g_edTime;
static HFONT hfTitle, hfLabel, hfInput, hfBtn;
static HBRUSH hEditBrush;
static HPEN hBorderPen, hCornerPen, hBtnPen, hBtnHotPen;
static WNDPROC g_oldEditProc;
static int g_inHover = 0;      /* 0 无  1 确定  2 取消  3 关闭 */
static BOOL g_inDragging = FALSE;
static POINT g_inDragOff;

static RECT InOkRect(void)     { RECT r = { 286, 162, 388, 200 }; return r; }
static RECT InCancelRect(void) { RECT r = { 400, 162, 494, 200 }; return r; }
static RECT InCloseRect(void)  { RECT r = { 468, 10, 506, 42 };  return r; }
static RECT InEdit1Rect(void)  { RECT r = { 26, 84, 494, 122 };  return r; }
static RECT InEdit2Rect(void)  { RECT r = { 26, 162, 246, 200 }; return r; }

static LRESULT CALLBACK EditKeyProc(HWND h, UINT m, WPARAM w, LPARAM l)
{
    if (m == WM_KEYDOWN && (w == VK_RETURN || w == VK_ESCAPE))
    {
        SendMessageW(GetParent(h), WM_KEYDOWN, w, l);
        return 0;
    }
    return CallWindowProcW(g_oldEditProc, h, m, w, l);
}

static void FinishInput(HWND hwnd, BOOL ok)
{
    wchar_t content[256] = { 0 }, time[64] = { 0 };
    if (ok)
    {
        GetWindowTextW(g_edContent, content, 255);
        GetWindowTextW(g_edTime, time, 63);
        TrimW(content); TrimW(time);
    }
    char out[1024];
    int n = WideCharToMultiByte(CP_UTF8, 0, time, (int)wcslen(time), out, sizeof(out) - 2, NULL, NULL);
    if (n < 0) n = 0;
    out[n] = '|';
    int m = WideCharToMultiByte(CP_UTF8, 0, content, (int)wcslen(content), out + n + 1, sizeof(out) - n - 3, NULL, NULL);
    if (m < 0) m = 0;
    out[n + 1 + m] = 0;
    HANDLE h = CreateFileW(g_inputPath, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h != INVALID_HANDLE_VALUE)
    {
        DWORD wr = 0;
        WriteFile(h, out, (DWORD)(n + 1 + m), &wr, NULL);
        CloseHandle(h);
    }
    DestroyWindow(hwnd);
}

static void DrawInputBtn(HDC hdc, RECT r, const wchar_t *txt, BOOL hot, BOOL primary)
{
    HBRUSH oldBr = (HBRUSH)SelectObject(hdc, hot ? g_buttonHotBrush :
                                        (primary ? (HBRUSH)GetStockObject(NULL_BRUSH) : g_buttonBrush));
    HPEN oldPen = (HPEN)SelectObject(hdc, hot || primary ? hBtnHotPen : hBtnPen);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, 8, 8);
    SelectObject(hdc, oldBr); SelectObject(hdc, oldPen);
    DrawTextAt(hdc, txt, hfBtn, hot || primary ? WHITE : SOFT,
               r.left, r.top, r.right - r.left, r.bottom - r.top,
               DT_CENTER | DT_VCENTER | DT_SINGLELINE);
}

static LRESULT CALLBACK InputProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    switch (msg)
    {
    case WM_CREATE:
    {
        InitPaths();
        hfTitle = MakeFont(18, 1, L"Microsoft YaHei");
        hfLabel = MakeFont(12, 0, L"Microsoft YaHei");
        hfInput = MakeFont(14, 0, L"Microsoft YaHei");
        hfBtn   = MakeFont(13, 0, L"Microsoft YaHei");
        hEditBrush  = CreateSolidBrush(RGB(10, 22, 36));
        hBorderPen  = CreatePen(PS_SOLID, 1, RGB(0, 130, 160));
        hCornerPen  = CreatePen(PS_SOLID, 2, RGB(0, 190, 225));
        hBtnPen     = CreatePen(PS_SOLID, 1, RGB(0, 100, 125));
        hBtnHotPen  = CreatePen(PS_SOLID, 1, CYAN);
        g_buttonBrush    = CreateSolidBrush(RGB(10, 38, 54));
        g_buttonHotBrush = CreateSolidBrush(RGB(16, 65, 85));
        g_divPen    = CreatePen(PS_SOLID, 1, RGB(0, 80, 105));
        HRGN rgn = CreateRoundRectRgn(0, 0, 521, 271, 24, 24);
        SetWindowRgn(hwnd, rgn, TRUE);

        RECT e1 = InEdit1Rect(), e2 = InEdit2Rect();
        g_edContent = CreateWindowExW(0, L"EDIT", L"", WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL,
                                      e1.left, e1.top, e1.right - e1.left, e1.bottom - e1.top,
                                      hwnd, (HMENU)(INT_PTR)ID_ED_CONTENT, g_hInst, NULL);
        g_edTime = CreateWindowExW(0, L"EDIT", L"", WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL,
                                   e2.left, e2.top, e2.right - e2.left, e2.bottom - e2.top,
                                   hwnd, (HMENU)(INT_PTR)ID_ED_TIME, g_hInst, NULL);
        SendMessageW(g_edContent, WM_SETFONT, (WPARAM)hfInput, TRUE);
        SendMessageW(g_edTime, WM_SETFONT, (WPARAM)hfInput, TRUE);
        g_oldEditProc = (WNDPROC)SetWindowLongPtrW(g_edContent, GWLP_WNDPROC, (LONG_PTR)EditKeyProc);
        SetWindowLongPtrW(g_edTime, GWLP_WNDPROC, (LONG_PTR)EditKeyProc);
        SetFocus(g_edContent);
        return 0;
    }
    case WM_CTLCOLOREDIT:
        SetBkMode((HDC)wp, TRANSPARENT);
        SetTextColor((HDC)wp, WHITE);
        return (LRESULT)hEditBrush;
    case WM_PAINT:
    {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        RECT r; GetClientRect(hwnd, &r);
        HBRUSH bg = CreateSolidBrush(BG);
        FillRect(hdc, &r, bg); DeleteObject(bg);
        HBRUSH oldFill = (HBRUSH)SelectObject(hdc, GetStockObject(NULL_BRUSH));
        HPEN oldPen = (HPEN)SelectObject(hdc, hBorderPen);
        RoundRect(hdc, 1, 1, r.right - 2, r.bottom - 2, 24, 24);
        SelectObject(hdc, oldPen);

        oldPen = (HPEN)SelectObject(hdc, hCornerPen);
        MoveToEx(hdc, 10, 34, NULL); LineTo(hdc, 10, 10); LineTo(hdc, 34, 10);
        MoveToEx(hdc, r.right - 34, r.bottom - 10, NULL); LineTo(hdc, r.right - 10, r.bottom - 10); LineTo(hdc, r.right - 10, r.bottom - 34);
        SelectObject(hdc, oldPen);
        SelectObject(hdc, oldFill);

        SetBkMode(hdc, TRANSPARENT);
        HBRUSH oldBr = (HBRUSH)SelectObject(hdc, g_cyanBrush);
        Ellipse(hdc, 24, 21, 36, 33);
        SelectObject(hdc, oldBr);
        DrawTextAt(hdc, L"添加待办", hfTitle, SOFT, 46, 12, 220, 30, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        RECT cr = InCloseRect();
        DrawTextAt(hdc, L"×", hfTitle, g_inHover == 3 ? WHITE : DIM,
                   cr.left, cr.top, cr.right - cr.left, cr.bottom - cr.top,
                   DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        Line(hdc, 26, 48, 494, 48, g_divPen);

        DrawTextAt(hdc, L"待办内容", hfLabel, SOFT, 26, 58, 200, 20, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        DrawTextAt(hdc, L"提醒时间", hfLabel, SOFT, 26, 136, 200, 20, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        RECT e1 = InEdit1Rect(), e2 = InEdit2Rect();
        oldFill = (HBRUSH)SelectObject(hdc, GetStockObject(NULL_BRUSH));
        BOOL f1 = (GetFocus() == g_edContent);
        BOOL f2 = (GetFocus() == g_edTime);
        oldPen = (HPEN)SelectObject(hdc, f1 ? hBtnHotPen : hBtnPen);
        RoundRect(hdc, e1.left, e1.top, e1.right, e1.bottom, 6, 6);
        SelectObject(hdc, f2 ? hBtnHotPen : hBtnPen);
        RoundRect(hdc, e2.left, e2.top, e2.right, e2.bottom, 6, 6);
        SelectObject(hdc, oldPen); SelectObject(hdc, oldFill);

        DrawInputBtn(hdc, InOkRect(), L"确定", g_inHover == 1, TRUE);
        DrawInputBtn(hdc, InCancelRect(), L"取消", g_inHover == 2, FALSE);
        DrawTextAt(hdc, L"提醒时间可填 14:30 或 2026-12-31 14:30，留空则不提醒",
                   hfLabel, MUTED, 26, 214, 468, 20, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        DrawTextAt(hdc, L"回车确定 · Esc 取消", hfLabel, DIM, 26, 240, 300, 20,
                   DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        EndPaint(hwnd, &ps);
        return 0;
    }
    case WM_ERASEBKGND:
        return 1;
    case WM_SETFOCUS:
        SetFocus(g_edContent);
        return 0;
    case WM_LBUTTONDOWN:
    {
        int x = LOWORD(lp), y = HIWORD(lp);
        RECT ok = InOkRect(), ca = InCancelRect(), cl = InCloseRect();
        if (x >= ok.left && x < ok.right && y >= ok.top && y < ok.bottom) { FinishInput(hwnd, TRUE); return 0; }
        if (x >= ca.left && x < ca.right && y >= ca.top && y < ca.bottom) { FinishInput(hwnd, FALSE); return 0; }
        if (x >= cl.left && x < cl.right && y >= cl.top && y < cl.bottom) { FinishInput(hwnd, FALSE); return 0; }
        if (y < 48)
        {
            POINT cur; GetCursorPos(&cur);
            RECT wr; GetWindowRect(hwnd, &wr);
            g_inDragOff.x = cur.x - wr.left; g_inDragOff.y = cur.y - wr.top;
            g_inDragging = TRUE;
            SetCapture(hwnd);
            return 0;
        }
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    case WM_MOUSEMOVE:
    {
        int x = LOWORD(lp), y = HIWORD(lp);
        if (g_inDragging)
        {
            POINT cur; GetCursorPos(&cur);
            MoveWindow(hwnd, cur.x - g_inDragOff.x, cur.y - g_inDragOff.y, 520, 270, TRUE);
            return 0;
        }
        RECT ok = InOkRect(), ca = InCancelRect(), cl = InCloseRect();
        int hv = 0;
        if (x >= ok.left && x < ok.right && y >= ok.top && y < ok.bottom) hv = 1;
        else if (x >= ca.left && x < ca.right && y >= ca.top && y < ca.bottom) hv = 2;
        else if (x >= cl.left && x < cl.right && y >= cl.top && y < cl.bottom) hv = 3;
        if (hv != g_inHover) { g_inHover = hv; InvalidateRect(hwnd, NULL, FALSE); }
        return 0;
    }
    case WM_LBUTTONUP:
        if (g_inDragging) { g_inDragging = FALSE; ReleaseCapture(); }
        return 0;
    case WM_KEYDOWN:
        if (wp == VK_RETURN) { FinishInput(hwnd, TRUE); return 0; }
        if (wp == VK_ESCAPE) { FinishInput(hwnd, FALSE); return 0; }
        return 0;
    case WM_DESTROY:
        DeleteObject(hfTitle); DeleteObject(hfLabel); DeleteObject(hfInput); DeleteObject(hfBtn);
        DeleteObject(hEditBrush); DeleteObject(hBorderPen); DeleteObject(hCornerPen);
        DeleteObject(hBtnPen); DeleteObject(hBtnHotPen);
        DeleteObject(g_buttonBrush); DeleteObject(g_buttonHotBrush); DeleteObject(g_divPen);
        g_buttonBrush = g_buttonHotBrush = NULL; g_divPen = NULL;
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static int RunInputHelper(HINSTANCE hInst)
{
    WNDCLASSW wc = { 0 };
    wc.lpfnWndProc = InputProc;
    wc.hInstance = hInst;
    wc.hbrBackground = (HBRUSH)GetStockObject(BLACK_BRUSH);
    wc.lpszClassName = L"NeonClockInput";
    wc.hCursor = LoadCursorW(NULL, IDC_ARROW);
    wc.style = CS_HREDRAW | CS_VREDRAW;
    RegisterClassW(&wc);
    RECT work; SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
    int x = work.left + (work.right - work.left - 520) / 2;
    int y = work.top + (work.bottom - work.top - 270) / 2;
    HWND hwnd = CreateWindowExW(WS_EX_APPWINDOW | WS_EX_TOPMOST, L"NeonClockInput", L"添加待办",
                                WS_POPUP | WS_VISIBLE, x, y, 520, 270, NULL, NULL, hInst, NULL);
    if (!hwnd) return 1;
    MSG msg;
    while (GetMessageW(&msg, NULL, 0, 0))
    {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return 0;
}

static void AddTodoDialog(void)
{
    wchar_t exe[MAX_PATH];
    GetModuleFileNameW(NULL, exe, MAX_PATH);
    wchar_t cmd[MAX_PATH + 32];
    swprintf(cmd, MAX_PATH + 32, L"\"%s\" --todo-input", exe);
    STARTUPINFOW si; PROCESS_INFORMATION pi;
    memset(&si, 0, sizeof(si)); si.cb = sizeof(si);
    memset(&pi, 0, sizeof(pi));
    if (!CreateProcessW(exe, cmd, NULL, NULL, FALSE, 0, NULL, NULL, &si, &pi)) return;
    WaitForSingleObject(pi.hProcess, 120000);
    CloseHandle(pi.hThread); CloseHandle(pi.hProcess);

    HANDLE h = CreateFileW(g_inputPath, GENERIC_READ, 0, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (h == INVALID_HANDLE_VALUE) return;
    DWORD sz = GetFileSize(h, NULL);
    char *buf = NULL;
    if (sz > 0 && sz < 4096)
    {
        buf = (char *)malloc(sz + 1);
        DWORD rd = 0;
        if (buf && ReadFile(h, buf, sz, &rd, NULL))
        {
            buf[rd] = 0;
            char *bar = strchr(buf, '|');
            if (bar)
            {
                *bar = 0;
                wchar_t spec[64] = { 0 }, content[MAX_TEXT] = { 0 };
                MultiByteToWideChar(CP_UTF8, 0, buf, -1, spec, 63);
                MultiByteToWideChar(CP_UTF8, 0, bar + 1, -1, content, MAX_TEXT - 1);
                TrimW(content); TrimW(spec);
                if (content[0] && g_todoCount < MAX_TODOS)
                {
                    Todo t; memset(&t, 0, sizeof(t));
                    ParseDue(spec, &t);
                    wcsncpy(t.text, content, MAX_TEXT - 1);
                    g_todos[g_todoCount++] = t;
                    SaveTodos();
                }
            }
        }
        if (buf) free(buf);
    }
    CloseHandle(h);
    DeleteFileW(g_inputPath);
}

static LRESULT CALLBACK WndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp)
{
    switch (msg)
    {
    case WM_CREATE:
        g_hwnd = hwnd;
        ImmAssociateContext(hwnd, NULL);
        MakeResources();
        InitPaths();
        LoadTodos();
        SetTimer(hwnd, 1, 100, NULL);   /* 100ms 采样系统时间，走时零累积误差 */
        return 0;

    case WM_DESTROY:
        KillTimer(hwnd, 1);
        FreeBase();
        FreeResources();
        PostQuitMessage(0);
        return 0;

    case WM_TIMER:
        LoadTodos();
        {
            SYSTEMTIME st; GetBeijingTime(&st);
            if (IsWindowVisible(hwnd))
            {
                CheckReminders(&st);
                if (!IsIconic(hwnd))
                {
                    int secKey = st.wHour * 3600 + st.wMinute * 60 + st.wSecond;
                    if (secKey != g_lastSecKey)
                    {
                        g_lastSecKey = secKey;
                        InvalidateRect(hwnd, &g_rightRect, FALSE);
                    }
                    /* 秒针按毫秒平滑扫动：仅重绘表盘区域，顶部静区永不参与重绘 */
                    InvalidateRect(hwnd, &g_dialRect, FALSE);
                }
            }
        }
        return 0;

    case WM_NEXT_ALERT:
        ShowNextAlert();
        return 0;

    case WM_SIZE:
        EnsureFonts();
        ComputeLayout(LOWORD(lp), HIWORD(lp), NULL, NULL, NULL);
        FreeBase();
        ApplyRegion(LOWORD(lp), HIWORD(lp));
        InvalidateRect(hwnd, NULL, FALSE);
        return 0;

    case WM_PAINT:
        OnPaint(hwnd);
        return 0;

    case WM_ERASEBKGND:
        return 1;

    case WM_KEYDOWN:
        if (wp == VK_ESCAPE) DestroyWindow(hwnd);
        else if (wp == VK_F9)
        {
            g_topMost = !g_topMost;
            SetWindowPos(hwnd, g_topMost ? HWND_TOPMOST : HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
        else if (wp == VK_F10) ToggleMini();
        return 0;

    case WM_COMMAND:
        switch (LOWORD(wp))
        {
        case IDM_TOPMOST:
            g_topMost = !g_topMost;
            SetWindowPos(hwnd, g_topMost ? HWND_TOPMOST : HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            break;
        case IDM_DESKTOP: ToggleDesktop(); break;
        case IDM_MINI: ToggleMini(); break;
        case IDM_ADD: AddTodoDialog(); break;
        case IDM_EXIT: DestroyWindow(hwnd); break;
        }
        return 0;

    case WM_LBUTTONDOWN:
    {
        int x = LOWORD(lp), y = HIWORD(lp);
        int b = ButtonAt(x, y);
        if (b == 0) { ToggleMini(); return 0; }
        if (b == 1) { ShowWindow(hwnd, SW_MINIMIZE); return 0; }
        if (b == 2) { DestroyWindow(hwnd); return 0; }
        if (x >= g_addBtn.left && x < g_addBtn.right && y >= g_addBtn.top && y < g_addBtn.bottom)
        {
            g_hoverAdd = 1;
            InvalidateRect(hwnd, &g_addBtn, FALSE);
            UpdateWindow(hwnd);
            AddTodoDialog();
            g_hoverAdd = 0;
            InvalidateRect(hwnd, &g_rightRect, FALSE);
            return 0;
        }
        int row = TodoRowAt(x, y);
        if (row >= 0)
        {
            g_todos[row].done = !g_todos[row].done;
            SaveTodos();
            InvalidateRect(hwnd, &g_rightRect, FALSE);
            return 0;
        }
        int dir = HitResize(x, y);
        if (dir)
        {
            g_resizing = TRUE; g_resizeDir = dir;
            GetCursorPos(&g_rsMouse); GetWindowRect(hwnd, &g_rsLoc);
            g_rsSize.cx = g_rsLoc.right - g_rsLoc.left;
            g_rsSize.cy = g_rsLoc.bottom - g_rsLoc.top;
        }
        else
        {
            g_dragging = TRUE;
            g_dragOff.x = x; g_dragOff.y = y;
        }
        SetCapture(hwnd);
        return 0;
    }

    case WM_MOUSEMOVE:
    {
        int x = LOWORD(lp), y = HIWORD(lp);
        if (g_resizing)
        {
            POINT cur; GetCursorPos(&cur);
            int dx = cur.x - g_rsMouse.x, dy = cur.y - g_rsMouse.y;
            int nx = g_rsLoc.left, ny = g_rsLoc.top;
            int nw = g_rsSize.cx, nh = g_rsSize.cy;
            int maxW = GetSystemMetrics(SM_CXSCREEN), maxH = GetSystemMetrics(SM_CYSCREEN);
            if (g_resizeDir == 1 || g_resizeDir == 5 || g_resizeDir == 7) { nx += dx; nw -= dx; }
            if (g_resizeDir == 2 || g_resizeDir == 6 || g_resizeDir == 8) { nw += dx; }
            if (g_resizeDir == 3 || g_resizeDir == 5 || g_resizeDir == 6) { ny += dy; nh -= dy; }
            if (g_resizeDir == 4 || g_resizeDir == 7 || g_resizeDir == 8) { nh += dy; }
            if (nw < MIN_W) { if (g_resizeDir == 1 || g_resizeDir == 5 || g_resizeDir == 7) nx -= (MIN_W - nw); nw = MIN_W; }
            if (nh < MIN_H) { if (g_resizeDir == 3 || g_resizeDir == 5 || g_resizeDir == 6) ny -= (MIN_H - nh); nh = MIN_H; }
            if (nw > maxW) { nw = maxW; if (g_resizeDir == 1 || g_resizeDir == 5 || g_resizeDir == 7) nx = 0; }
            if (nh > maxH) { nh = maxH; if (g_resizeDir == 3 || g_resizeDir == 5 || g_resizeDir == 6) ny = 0; }
            MoveWindow(hwnd, nx, ny, nw, nh, TRUE);
            g_desktopMax = FALSE;
            return 0;
        }
        if (g_dragging)
        {
            POINT cur; GetCursorPos(&cur);
            RECT wr; GetWindowRect(hwnd, &wr);
            MoveWindow(hwnd, cur.x - g_dragOff.x, cur.y - g_dragOff.y,
                       wr.right - wr.left, wr.bottom - wr.top, TRUE);
            return 0;
        }
        int hb = ButtonAt(x, y);
        int dir = hb < 0 ? HitResize(x, y) : 0;
        LPTSTR cursorId = IDC_SIZEALL;
        if (dir == 1 || dir == 2) cursorId = IDC_SIZEWE;
        else if (dir == 3 || dir == 4) cursorId = IDC_SIZENS;
        else if (dir == 5 || dir == 8) cursorId = IDC_SIZENWSE;
        else if (dir == 6 || dir == 7) cursorId = IDC_SIZENESW;
        else if (hb >= 0 || (x >= g_addBtn.left && x < g_addBtn.right && y >= g_addBtn.top && y < g_addBtn.bottom))
            cursorId = IDC_HAND;
        SetCursor(LoadCursor(NULL, cursorId));
        int ha = (x >= g_addBtn.left && x < g_addBtn.right && y >= g_addBtn.top && y < g_addBtn.bottom) ? 1 : 0;
        if (hb != g_hoverBtn || ha != g_hoverAdd)
        {
            RECT rc; GetClientRect(hwnd, &rc);
            RECT bs[3]; GetButtons(rc.right, rc.bottom, bs);
            int oldHb = g_hoverBtn, oldHa = g_hoverAdd;
            g_hoverBtn = hb; g_hoverAdd = ha;
            if (oldHb >= 0 && oldHb != hb) InvalidateRect(hwnd, &bs[oldHb], FALSE);
            if (hb >= 0 && hb != oldHb) InvalidateRect(hwnd, &bs[hb], FALSE);
            if (oldHa != ha && g_addBtn.right > g_addBtn.left) InvalidateRect(hwnd, &g_addBtn, FALSE);
        }
        return 0;
    }

    case WM_LBUTTONUP:
        g_dragging = FALSE; g_resizing = FALSE; g_resizeDir = 0;
        ReleaseCapture();
        return 0;

    case WM_RBUTTONUP:
    {
        int x = LOWORD(lp), y = HIWORD(lp);
        int row = TodoRowAt(x, y);
        HMENU menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, IDM_ADD, L"添加待办");
        if (row >= 0)
        {
            AppendMenuW(menu, MF_STRING, IDM_DONE, g_todos[row].done ? L"标为未完成" : L"标为已完成");
            AppendMenuW(menu, MF_STRING, IDM_DEL, L"删除该待办");
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (LONG_PTR)row);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, NULL);
        AppendMenuW(menu, MF_STRING, IDM_TOPMOST, L"置顶显示");
        AppendMenuW(menu, MF_STRING, IDM_DESKTOP, L"铺满桌面");
        AppendMenuW(menu, MF_STRING, IDM_MINI, L"迷你窗口");
        AppendMenuW(menu, MF_SEPARATOR, 0, NULL);
        AppendMenuW(menu, MF_STRING, IDM_EXIT, L"退出");
        POINT pt; GetCursorPos(&pt);
        int cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, NULL);
        DestroyMenu(menu);
        if (cmd == IDM_ADD) AddTodoDialog();
        else if (cmd == IDM_DONE && row >= 0)
        {
            g_todos[row].done = !g_todos[row].done;
            SaveTodos(); InvalidateRect(hwnd, &g_rightRect, FALSE);
        }
        else if (cmd == IDM_DEL && row >= 0)
        {
            memmove(&g_todos[row], &g_todos[row + 1], (g_todoCount - row - 1) * sizeof(Todo));
            g_todoCount--;
            SaveTodos(); InvalidateRect(hwnd, &g_rightRect, FALSE);
        }
        else if (cmd == IDM_TOPMOST)
        {
            g_topMost = !g_topMost;
            SetWindowPos(hwnd, g_topMost ? HWND_TOPMOST : HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
        else if (cmd == IDM_DESKTOP) ToggleDesktop();
        else if (cmd == IDM_MINI) ToggleMini();
        else if (cmd == IDM_EXIT) DestroyWindow(hwnd);
        return 0;
    }

    case WM_LBUTTONDBLCLK:
        ToggleDesktop();
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

int WINAPI wWinMain(HINSTANCE hInst, HINSTANCE hPrev, PWSTR cmd, int nShow)
{
    g_hInst = hInst;
    InitPaths();
    if (cmd && wcsstr(cmd, L"--todo-input")) return RunInputHelper(hInst);

    WNDCLASSW wc = { 0 };
    wc.lpfnWndProc = WndProc;
    wc.hInstance = hInst;
    wc.hIcon = LoadIconW(hInst, MAKEINTRESOURCEW(1));
    wc.hCursor = LoadCursorW(NULL, IDC_SIZEALL);
    wc.hbrBackground = (HBRUSH)GetStockObject(BLACK_BRUSH);
    wc.lpszClassName = L"NeonClockWin32";
    wc.style = CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS;
    RegisterClassW(&wc);

    WNDCLASSW ac = { 0 };
    ac.lpfnWndProc = AlertProc;
    ac.hInstance = hInst;
    ac.hCursor = LoadCursorW(NULL, IDC_ARROW);
    ac.hbrBackground = (HBRUSH)GetStockObject(BLACK_BRUSH);
    ac.lpszClassName = L"NeonClockAlert";
    ac.style = CS_HREDRAW | CS_VREDRAW;
    RegisterClassW(&ac);

    RECT work; SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
    g_normalLoc.x = work.left + (work.right - work.left - g_normalSize.cx) / 2;
    g_normalLoc.y = work.top + (work.bottom - work.top - g_normalSize.cy) / 2;

    HWND hwnd = CreateWindowExW(WS_EX_APPWINDOW, wc.lpszClassName, L"北京时间",
                                WS_POPUP | WS_VISIBLE,
                                g_normalLoc.x, g_normalLoc.y, g_normalSize.cx, g_normalSize.cy,
                                NULL, NULL, hInst, NULL);
    if (!hwnd) return 1;
    SendMessageW(hwnd, WM_SETICON, ICON_BIG, (LPARAM)wc.hIcon);
    SendMessageW(hwnd, WM_SETICON, ICON_SMALL, (LPARAM)wc.hIcon);
    ApplyRegion(g_normalSize.cx, g_normalSize.cy);

    MSG msg;
    while (GetMessageW(&msg, NULL, 0, 0))
    {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return (int)msg.wParam;
}
