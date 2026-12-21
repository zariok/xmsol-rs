// Headless stubs for everything game.cpp / xml.cpp reference that lives in the
// Win32 UI part of the program (xmsol.cpp, lang.cpp, save.cpp).
// Where a function is reproduced from the original it is copied verbatim and
// marked "copied from <file>".
#include "hdr.h"
#include "xmsol.h"
#include "gd.h"
#include <stdarg.h>

std::wstring gd_rulesText;
int gd_saveGameStatCount=0;
int gd_msgCount=0;
std::string gd_rulesDir;

// ---------------------------------------------------------------- globals (xmsol.cpp)
// Defaults are those of xmsol.cpp (what a fresh install uses).
int globalAutoplay=1, suspendTime, notdraw, speedAccel=1,
SCORE_UNDO=100, SCORE_WRONG_MOVE=20, SCORE_REDEAL=20, SCORE_UNHIDE=10,
SCORE_FOUNDATION=100, SCORE_TIME=4, SCORE_BONUS=5000;
bool mustLoadRules=false;
Darray<Tgame*> games;
TCHAR gameName[128];
HWND hWin, rulesWnd;
Tanim animation[ANIM_MAX]={{0, 0}, {100, 1}, {200, 1}, {150, 1}, {50, 1}};
TplayerFile playerFile;
Tboard board;
unsigned seedGlobal;

// ---------------------------------------------------------------- Win32 redirects (see pre.h)
static HWND const RULES_CTRL=(HWND)0x10;
BOOL gd_SetWindowText(HWND w, LPCTSTR text){
	if(w==RULES_CTRL) gd_rulesText=text;
	return TRUE;
}
HWND gd_GetDlgItem(HWND, int){ return RULES_CTRL; }
UINT_PTR gd_SetTimer(HWND, UINT_PTR id, UINT, TIMERPROC){ return id; }
BOOL gd_KillTimer(HWND, UINT_PTR){ return TRUE; }

// ---------------------------------------------------------------- UI / drawing stubs
void invalidate(){}
void status(int, TCHAR *, ...){}
void statusScore(){}
void statusDone(){}
void statusMoves(){}
void statusTime(){}
void statusNcard(){}
void statusSeed(){}
void updateStatus(){}
void Tboard::animate(int, int, int, int){}
void Tboard::invalidateColumn(int, int, int){}

void msg(char *text, ...){
	gd_msgCount++;
	va_list ap; va_start(ap, text);
	fprintf(stderr, "msg: "); vfprintf(stderr, text, ap); fprintf(stderr, "\n");
	va_end(ap);
}
void msglng(int, char *text, ...){
	gd_msgCount++;
	va_list ap; va_start(ap, text);
	fprintf(stderr, "msglng: "); vfprintf(stderr, text, ap); fprintf(stderr, "\n");
	va_end(ap);
}

// ---------------------------------------------------------------- lang.cpp
// No language file is loaded, so lng() always returns the English default.
static TCHAR *recycl[16];
TCHAR *lng(int, char *s){
	if(!s) return 0;
	static int ind;
	int len=(int)strlen(s)+1;
	TCHAR *w= new TCHAR[len];
	MultiByteToWideChar(CP_ACP, 0, s, -1, w, len);
	delete[] recycl[ind];
	recycl[ind]=w;
	ind++;
	if(ind==sizeA(recycl)) ind=0;
	return w;
}
WCHAR *lng(int, WCHAR *s){ return s; }

//copied from lang.cpp
TCHAR *cutPath(TCHAR *s)
{
	TCHAR *t;
	t=s+lstrlen(s);
	while(t>=s && *t!='\\' && *t!='/') t--;
	t++;
	return t;
}

// loadRules() asks for "<exe dir>\rules\*.xml"; we map it to the rules dir given on the command line.
void getExeDir(TCHAR *fn, const TCHAR *e)
{
	std::string dir=gd_rulesDir;
	if(!dir.empty() && dir.back()!='\\' && dir.back()!='/') dir+='\\';
	const TCHAR *prefix=_T("rules\\");
	if(!_tcsncmp(e, prefix, 6)) e+=6;
	TCHAR *p=fn;
	for(size_t i=0; i<dir.size(); i++) *p++=(TCHAR)dir[i];
	*p=0;
	lstrcpy(p, e);
}

// ---------------------------------------------------------------- xmsol.cpp
//copied from xmsol.cpp (append formatted text to a buffer)
int dtprintf(Darray<WCHAR> &buf, WCHAR *fmt, ...)
{
	int n, len;
	va_list v;
	va_start(v, fmt);
	if(buf.len>0 && buf[buf.len-1]==0) buf--;
	for(len=max(buf.capacity-buf.len, 128);; len*=2){
		n=_vsnwprintf(buf+=len, len, fmt, v);
		if(n>=0 && n<len){
			buf -= len-n;
			break; //OK
		}
		buf-=len;
		if(len>10000000) break; //error
	}
	*buf++=0;
	va_end(v);
	return n;
}

//copied from xmsol.cpp: hidden top cards are in game Blind Patience
int Tboard::unhide(int cell, int ind)
{
	Tcell *c= &cells[cell];
	if(c->hidden[ind] && ind==c->Ncards-1 && c->onhid!=ONHID_BLOCKED){
		int i= int(c-cells);
		if(move(i, i, MOVE_UNHIDE)){
			autoPlay();
			return 1;
		}
	}
	return 0;
}

//copied from xmsol.cpp
int Tboard::testDrag()
{
	int i;
	if(!dragCount) return 1;
	for(i=0; i<cells.len; i++){
		if(testMove(i, dragCell, dragInd, 1)) return 0;
	}
	return 2;
}

// ---------------------------------------------------------------- save.cpp (player statistics file)
TplayerFile::~TplayerFile(){}
void TplayerFile::saveGameStat(Tboard *){ gd_saveGameStatCount++; }
void TplayerFile::deletePosition(TCHAR *, DWORD){}
