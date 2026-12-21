// Forced-include header (cl /FI pre.h) used for every translation unit of the
// golden-dump tool, including the UNMODIFIED original game.cpp / xml.cpp.
// It reproduces the preamble of the original hdr.h, includes <windows.h>, and
// then redirects a few Win32 calls (window text / timers) to harmless stubs by
// macro, so the original sources compile and run headless.
#pragma once
#define _CRT_SECURE_NO_DEPRECATE 1
#define _CRT_NON_CONFORMING_SWPRINTFS
#ifndef _WIN32_IE
#define _WIN32_IE 0x0400
#endif
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x500
#endif
#define _USE_32BIT_TIME_T
#include <windows.h>

// stubs implemented in stubs.cpp
BOOL gd_SetWindowText(HWND w, LPCTSTR text);
HWND gd_GetDlgItem(HWND parent, int id);
UINT_PTR gd_SetTimer(HWND w, UINT_PTR id, UINT ms, TIMERPROC p);
BOOL gd_KillTimer(HWND w, UINT_PTR id);

#undef SetWindowText
#undef GetDlgItem
#undef SetTimer
#undef KillTimer
#define SetWindowText gd_SetWindowText
#define GetDlgItem gd_GetDlgItem
#define SetTimer gd_SetTimer
#define KillTimer gd_KillTimer
