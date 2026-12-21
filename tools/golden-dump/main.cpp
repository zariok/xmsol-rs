// xmsol golden-dump: headless driver around the ORIGINAL game.cpp engine.
// Produces reference data for the Rust port (see testdata/golden/FORMAT.md).
#include "hdr.h"
#include "xmsol.h"
#include "gd.h"
#include <string>
#include <vector>
#include <map>
#include <stdint.h>
#include <stdarg.h>

typedef std::string S;

static S fmt(const char *f, ...){
	va_list ap, ap2;
	va_start(ap, f);
	va_copy(ap2, ap);
	int n=vsnprintf(0, 0, f, ap);
	va_end(ap);
	S r((size_t)n, '\0');
	vsnprintf(&r[0], (size_t)n+1, f, ap2);
	va_end(ap2);
	return r;
}

// ------------------------------------------------------------------ output helpers
static void mkdirs(const S &p){
	for(size_t i=1; i<=p.size(); i++){
		if(i==p.size() || p[i]=='\\' || p[i]=='/'){
			S sub=p.substr(0, i);
			CreateDirectoryA(sub.c_str(), 0);
		}
	}
}

static long long totalBytes=0;
static void writeFile(const S &path, const S &data){
	FILE *f=fopen(path.c_str(), "wb");
	if(!f){ fprintf(stderr, "cannot write %s\n", path.c_str()); exit(2); }
	fwrite(data.data(), 1, data.size(), f);
	fclose(f);
	totalBytes+=(long long)data.size();
}

static S jstr(const WCHAR *w){
	S r="\"";
	for(; *w; w++){
		unsigned c=*w;
		if(c=='"') r+="\\\"";
		else if(c=='\\') r+="\\\\";
		else if(c=='\n') r+="\\n";
		else if(c=='\r') r+="\\r";
		else if(c=='\t') r+="\\t";
		else if(c<32 || c>126) r+=fmt("\\u%04x", c);
		else r+=(char)c;
	}
	return r+"\"";
}

static S slugOf(const WCHAR *w){
	S r;
	bool dash=false;
	for(; *w; w++){
		unsigned c=*w;
		if(c<128 && isalnum(c)){ if(dash && !r.empty()) r+='-'; dash=false; r+=(char)tolower(c); }
		else dash=true;
	}
	if(r.empty()) r="game";
	return r;
}

// ------------------------------------------------------------------ state encoding
static const char *HEX="0123456789abcdef";

// one cell: hex of card bytes, optionally followed by "/" + hex of hidden bitmask
static S cellStr(const Tcell &c){
	S s;
	bool anyHidden=false;
	for(int i=0; i<c.Ncards; i++){
		unsigned b=(unsigned char)c.cards[i];
		s+=HEX[b>>4]; s+=HEX[b&15];
		if(c.hidden[i]) anyHidden=true;
	}
	if(anyHidden){
		s+='/';
		int nb=(c.Ncards+7)/8;
		for(int k=0; k<nb; k++){
			unsigned v=0;
			for(int j=0; j<8 && k*8+j<c.Ncards; j++) if(c.hidden[k*8+j]) v|=1u<<j;
			s+=HEX[v>>4]; s+=HEX[v&15];
		}
	}
	return s;
}

static std::vector<S> snapshot(){
	std::vector<S> v;
	for(int i=0; i<board.cells.len; i++) v.push_back(cellStr(board.cells[i]));
	return v;
}

// [score, scoreWrongMove, scoreUndo, scoreUnhide, scoreRedeal, moves, doneCards, donePercent, finished, undoPos, redoPos, seed]
static S stateStr(){
	Tboard &b=board;
	return fmt("[%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%u]", b.score, b.scoreWrongMove, b.scoreUndo, b.scoreUnhide,
		b.scoreRedeal, b.moves, b.doneCards, b.donePercent, b.finished?1:0, b.undoPos, b.redoPos, b.seed);
}

static S cellsArr(const std::vector<S> &v){
	S s="[";
	for(size_t i=0; i<v.size(); i++){
		if(i) s+=',';
		s+='"'+v[i]+'"';
	}
	return s+"]";
}

static const int CELL0_N=25;
static S cell0Str(const Tcell0 &c, int e1=-1, int e2=-1, int e3=-1, int e4=-1, int nExtra=0){
	const int *p=(const int*)&c;
	S s="[";
	for(int i=0; i<CELL0_N; i++){ if(i) s+=','; s+=fmt("%d", p[i]); }
	int ex[4]={e1, e2, e3, e4};
	for(int i=0; i<nExtra; i++) s+=fmt(",%d", ex[i]);
	return s+"]";
}

static const char *finishName(Tgame *g){
	if(g->checkFinish==&Tboard::finishFoundation) return "foundation";
	if(g->checkFinish==&Tboard::finishFullFoundation) return "fullFoundation";
	if(g->checkFinish==&Tboard::finishFan) return "fan";
	return "?";
}

// ------------------------------------------------------------------ RNG dump
static S dumpRng(){
	static const unsigned seeds[]={0u, 1u, 2u, 12345u, 3735928559u, 4000000000u, 4294967295u};
	static const unsigned ns[]={0u, 1u, 2u, 3u, 7u, 10u, 13u, 52u, 104u, 208u, 1000u, 65536u, 4294967295u};
	S o="{\n\"rand\":[\n";
	bool first=true;
	for(unsigned sd : seeds){
		for(unsigned n : ns){
			Tboard b; b.seed=sd;
			if(!first) o+=",\n";
			first=false;
			o+=fmt("{\"seed\":%u,\"n\":%u,\"out\":[", sd, n);
			for(int i=0; i<1000; i++){ if(i) o+=','; o+=fmt("%u", b.rand(n)); }
			o+=fmt("],\"seedAfter\":%u}", b.seed);
		}
	}
	o+="\n],\n\"newSeed\":[\n";
	static const unsigned sgs[]={0u, 1u, 12345u, 3735928559u, 4000000000u};
	first=true;
	for(unsigned sg : sgs){
		Tboard b;
		seedGlobal=sg;
		if(!first) o+=",\n";
		first=false;
		o+=fmt("{\"seedGlobal\":%u,\"out\":[", sg);
		for(int i=0; i<1000; i++){ b.newSeed(); if(i) o+=','; o+=fmt("%u", b.seed); }
		o+=fmt("],\"seedGlobalAfter\":%u}", seedGlobal);
	}
	o+="\n],\n\"randUndo\":[\n";
	static const unsigned rseeds[]={1u, 12345u, 3735928559u};
	static const unsigned rns[]={13u, 52u, 104u};
	first=true;
	for(unsigned sd : rseeds){
		for(unsigned n : rns){
			Tboard b; b.seed=sd;
			if(!first) o+=",\n";
			first=false;
			o+=fmt("{\"seed\":%u,\"n\":%u,\"forward\":[", sd, n);
			for(int i=0; i<200; i++){ if(i) o+=','; o+=fmt("%u", b.rand(n)); }
			o+=fmt("],\"seedMid\":%u,\"backward\":[", b.seed);
			for(int i=0; i<200; i++){ if(i) o+=','; o+=fmt("%u", b.randUndo(n)); }
			o+=fmt("],\"seedEnd\":%u}", b.seed);
		}
	}
	o+="\n]\n}\n";
	return o;
}

// ------------------------------------------------------------------ independent PRNG (splitmix64) for choosing actions
struct Rng {
	uint64_t s;
	Rng(uint64_t seed):s(seed){}
	uint64_t next(){
		uint64_t z=(s+=0x9e3779b97f4a7c15ULL);
		z=(z^(z>>30))*0xbf58476d1ce4e5b9ULL;
		z=(z^(z>>27))*0x94d049bb133111ebULL;
		return z^(z>>31);
	}
	int below(int n){ return n<=0 ? 0 : (int)(next()%(uint64_t)n); }
};

// ------------------------------------------------------------------ UI action replication (see ACTIONS.md)
enum{ A_DRAG, A_CLICK, A_DBLCLICK, A_RCLICK, A_UNDO, A_REDO, A_UNDOALL, A_REDOALL, A_FF };
static const char *actName[]={"drag", "click", "dblclick", "rclick", "undo", "redo", "undoall", "redoall", "ff"};
struct Act { int type, a, b, c; };

// WM_LBUTTONDOWN (+ optional WM_LBUTTONUP at cell `dest`).  Returns:
//  -1 finished (ignored), -2 no drag started, -3 hidden card unhidden, >=0 stockClick result (stock) or move() result (drop)
static int uiLeftDownUp(int src, int ind, int dest){
	Tboard &b=board;
	if(b.finished) return -1;                       // lbuttondown
	b.dragging=false;
	b.dragCell=src;
	Tcell *c=&b.cells[src];
	if(c->type==CELL_STOCK){
		int r=b.stockClick(src);
		b.autoPlay();
		return r;
	}
	b.dragInd=ind;
	if(b.unhide(src, ind)) return -3;
	b.dragCount=c->Ncards-b.dragInd;
	if(b.testDrag()) return -2;
	b.dragging=true;                                // WM_LBUTTONUP
	b.dragging=false;
	int n=b.move(dest, src, ind);
	if(n) b.autoPlay();
	return n;
}

static bool sameState(const std::vector<S> &a, const S &sa, const std::vector<S> &b, const S &sb){
	return a==b && sa==sb;
}

static int execute(const Act &a){
	Tboard &b=board;
	switch(a.type){
		case A_DRAG:
			return uiLeftDownUp(a.a, a.b, a.c);
		case A_CLICK:
			return uiLeftDownUp(a.a, a.b, a.a);
		case A_DBLCLICK:{
			// Windows sends: DOWN, UP, DBLCLK, UP
			std::vector<S> s0=snapshot(); S st0=stateStr();
			if(b.finished) return -1;
			uiLeftDownUp(a.a, a.b, a.a);
			if(!b.finished){                        // lbuttondblclk
				b.dblclkMove(a.a);
				b.autoPlay();
			}
			return sameState(s0, st0, snapshot(), stateStr()) ? 0 : 1;
		}
		case A_RCLICK:{
			if(b.finished) return -1;               // rbuttondown
			if(b.unhide(a.a, a.b)) return -3;
			if(b.rightclkMove(a.a, a.b)){ b.autoPlay(); return 1; }
			b.calcDone();
			return 0;
		}
		default:{
			std::vector<S> s0=snapshot(); S st0=stateStr();
			switch(a.type){
				case A_UNDO: b.undo(); break;
				case A_REDO: b.redo(); break;
				case A_UNDOALL: b.undoAll(); break;
				case A_REDOALL: b.redoAll(); break;
				case A_FF: b.autoPlay(1); break;
			}
			return sameState(s0, st0, snapshot(), stateStr()) ? 0 : 1;
		}
	}
}

struct Legal { int src, ind, dest, count; };

static void enumLegal(std::vector<Legal> &out){
	Tboard &b=board;
	out.clear();
	for(int s=0; s<b.cells.len; s++){
		Tcell &c=b.cells[s];
		for(int i=0; i<c.Ncards; i++){
			if(c.hidden[i]) continue;               // testMove always returns 0 for hidden source cards
			for(int d=0; d<b.cells.len; d++){
				if(d==s) continue;
				int n=b.testMove(d, s, i);
				if(n>0){ Legal l={s, i, d, n}; out.push_back(l); }
			}
		}
	}
}

// can the mouse hit card `ind` of cell `s`?  (dir==NO piles only expose the top card; maxShow limits visible cards)
static bool uiReachable(int s, int ind){
	Tcell &c=board.cells[s];
	int start=c.Ncards-c.maxShow; if(start<0) start=0;
	if(ind<start) return false;
	if(c.dir==DIR_NO) return ind==c.Ncards-1;
	return true;
}

static int randUiInd(Rng &r, int s){
	Tcell &c=board.cells[s];
	if(c.Ncards==0) return 0;
	if(c.dir==DIR_NO) return c.Ncards-1;
	int start=c.Ncards-c.maxShow; if(start<0) start=0;
	return start+r.below(c.Ncards-start);
}

static Act chooseAction(Rng &r, const std::vector<Legal> &legal){
	Tboard &b=board;
	int nc=b.cells.len;
	std::vector<int> ui;
	for(size_t i=0; i<legal.size(); i++) if(uiReachable(legal[i].src, legal[i].ind)) ui.push_back((int)i);
	std::vector<int> stocks, nonEmpty;
	for(int i=0; i<nc; i++){
		if(b.cells[i].type==CELL_STOCK) stocks.push_back(i);
		if(b.cells[i].Ncards>0) nonEmpty.push_back(i);
	}
	int p=r.below(100);
	Act a={A_CLICK, 0, 0, 0};
	if(p<55 && !ui.empty()){
		const Legal &l=legal[ui[r.below((int)ui.size())]];
		a.type=A_DRAG; a.a=l.src; a.b=l.ind; a.c=l.dest;
	}
	else if(p<63 && !nonEmpty.empty()){            // (probably) illegal drag
		int s=nonEmpty[r.below((int)nonEmpty.size())];
		a.type=A_DRAG; a.a=s; a.b=randUiInd(r, s);
		int d=r.below(nc+1)-1;                      // -1 = dropped on nothing
		a.c=d;
	}
	else if(p<70 && !stocks.empty()){
		int s=stocks[r.below((int)stocks.size())];
		a.type=A_CLICK; a.a=s; a.b=randUiInd(r, s);
	}
	else if(p<76){
		int s= (!nonEmpty.empty() && r.below(10)<8) ? nonEmpty[r.below((int)nonEmpty.size())] : r.below(nc);
		a.type=A_DBLCLICK; a.a=s; a.b=randUiInd(r, s);
	}
	else if(p<83){
		int s= (!nonEmpty.empty() && r.below(10)<9) ? nonEmpty[r.below((int)nonEmpty.size())] : r.below(nc);
		a.type=A_RCLICK; a.a=s; a.b=randUiInd(r, s);
	}
	else if(p<89) a.type=A_UNDO;
	else if(p<93) a.type=A_REDO;
	else if(p<94) a.type=A_UNDOALL;
	else if(p<95) a.type=A_REDOALL;
	else if(p<97) a.type=A_FF;
	else{
		int s=r.below(nc);
		a.type=A_CLICK; a.a=s; a.b=randUiInd(r, s);
	}
	return a;
}

static S actionJson(const Act &a){
	S s=fmt("[\"%s\"", actName[a.type]);
	if(a.type==A_DRAG) s+=fmt(",%d,%d,%d", a.a, a.b, a.c);
	else if(a.type==A_CLICK || a.type==A_DBLCLICK || a.type==A_RCLICK) s+=fmt(",%d,%d", a.a, a.b);
	return s+"]";
}

// ------------------------------------------------------------------ per-game dumps
static const unsigned DEAL_SEEDS[]={1u, 2u, 12345u, 3735928559u, 4000000000u};
static const unsigned TRACE_SEEDS[]={1u, 12345u, 3735928559u};
static const int MAX_ACTIONS=150;
static const int LEGAL_EVERY=10;

static S runHeader(unsigned seed){
	Tboard &b=board;
	return fmt("\"seed\":%u,\"number\":%u,\"randomRank\":%d,\"waste\":%d,\"state\":%s,\"cells\":%s",
		seed, b.number, b.randomRank, b.waste, stateStr().c_str(), cellsArr(snapshot()).c_str());
}

static S dumpTrace(int gi, Tgame *g, unsigned seed){
	Tboard &b=board;
	b.seed=seed;
	b.newGame(g);
	S out="{\"k\":\"run\","+runHeader(seed)+"}\n";
	Rng rng(0x1234567ULL*(uint64_t)(gi+1) ^ ((uint64_t)seed*0x9e3779b1ULL) ^ 0xabcdefULL);
	std::vector<S> prev=snapshot();
	std::vector<Legal> legal;
	int afterFinish=0;
	for(int step=0; step<MAX_ACTIONS; step++){
		enumLegal(legal);
		Act a=chooseAction(rng, legal);
		int ret=execute(a);
		std::vector<S> cur=snapshot();
		out+=fmt("{\"k\":\"step\",\"i\":%d,\"a\":%s,\"r\":%d,\"s\":%s,\"c\":{", step, actionJson(a).c_str(), ret, stateStr().c_str());
		bool first=true;
		for(size_t i=0; i<cur.size(); i++){
			if(cur[i]!=prev[i]){
				if(!first) out+=',';
				first=false;
				out+=fmt("\"%d\":\"%s\"", (int)i, cur[i].c_str());
			}
		}
		out+="}";
		if(step%LEGAL_EVERY==0){
			// legal moves in the state BEFORE this action
			out+=",\"l\":[";
			for(size_t i=0; i<legal.size(); i++){
				if(i) out+=',';
				out+=fmt("[%d,%d,%d,%d]", legal[i].src, legal[i].ind, legal[i].dest, legal[i].count);
			}
			out+="]";
		}
		out+="}\n";
		prev.swap(cur);
		if(b.finished){ if(++afterFinish>=5) break; }
	}
	return out;
}

int main(int argc, char **argv){
	S rulesDir= argc>1 ? argv[1] : "C:\\Projects\\xmsol-master\\rules";
	S outDir= argc>2 ? argv[2] : "C:\\Projects\\xmsol-rs\\testdata\\golden";
	gd_rulesDir=rulesDir;
	while(!outDir.empty() && (outDir.back()=='\\' || outDir.back()=='/')) outDir.pop_back();

	mkdirs(outDir+"\\rules"); mkdirs(outDir+"\\deals"); mkdirs(outDir+"\\traces");

	loadRules();
	int ng=games.len;
	fprintf(stderr, "loaded %d games, %d msg() calls\n", ng, gd_msgCount);
	if(!ng) return 1;

	writeFile(outDir+"\\rng.json", dumpRng());

	static const char *c0names=
		"\"type\",\"x\",\"y\",\"dir\",\"spacing\",\"fill\",\"hideStyle\",\"deal\",\"redeal\",\"shuffle\",\"redealCount\",\"startCount\","
		"\"shape\",\"maxCount\",\"maxShow\",\"blockedBy0\",\"blockedBy1\",\"prevDir\",\"autoplay\",\"onhid\","
		"\"inRule\",\"outRule\",\"sameRule\",\"prevRule\",\"startRule\"";

	S index="[\n";
	std::map<S,int> usedSlugs;
	int variantWarn=0;
	for(int gi=0; gi<ng; gi++){
		Tgame *g=games[gi];
		S slug=slugOf(g->name);
		if(usedSlugs[slug]++) slug+=fmt("-%d", usedSlugs[slug]);
		S base=fmt("%03d-%s", gi, slug.c_str());
		index+=fmt("%s{\"index\":%d,\"name\":%s,\"file\":\"%s\"}", gi?",\n":"", gi, jstr(g->name).c_str(), base.c_str());

		// ---- rules
		gd_rulesText.clear();
		generRules(g);
		std::wstring rulesText=gd_rulesText;

		// deals (also needed to read post-newGame cell attributes)
		S deals=fmt("{\"index\":%d,\"name\":%s,\"deals\":[\n", gi, jstr(g->name).c_str());
		std::vector<S> cell0Seed1;
		const char *fin1=0;
		for(size_t si=0; si<sizeof(DEAL_SEEDS)/sizeof(*DEAL_SEEDS); si++){
			board.seed=DEAL_SEEDS[si];
			board.newGame(g);
			if(si) deals+=",\n";
			deals+="{"+runHeader(DEAL_SEEDS[si])+"}";
			std::vector<S> c0;
			for(int i=0; i<board.cells.len; i++) c0.push_back(cell0Str(board.cells[i], board.cells[i].prevInd, 0, 0, 0, 1));
			const char *fin=finishName(g);
			if(si==0){ cell0Seed1=c0; fin1=fin; }
			else if(c0!=cell0Seed1 || strcmp(fin, fin1)){
				variantWarn++;
				fprintf(stderr, "WARNING: game %d (%s): instantiated cells differ between seeds\n", gi, slug.c_str());
			}
		}
		deals+="\n]}\n";
		writeFile(outDir+"\\deals\\"+base+".json", deals);

		board.seed=1;
		board.newGame(g);
		S r=fmt("{\"index\":%d,\"name\":%s,\n\"game\":{\"pair\":%d,\"decks\":%d,\"suit\":%d,\"rank\":%d,\"autoplay\":%d,"
			"\"cards\":%d,\"stocks\":%d,\"ruleSeq\":%d,\"ruleSuit\":%d,\"ruleGroup\":%d,\"nsuit\":%d,\"nrank\":%d,\"checkFinish\":\"%s\"},\n",
			gi, jstr(g->name).c_str(), g->pair, g->decks, g->suit, g->rank, g->autoplay, g->cards, g->stocks,
			g->ruleSeq, g->ruleSuit, g->ruleGroup, g->Nsuit(), g->Nrank(), finishName(g));
		r+=fmt("\"cell0_fields\":[%s],\n\"templates_extra_fields\":[\"w\",\"h\",\"repeat\",\"lines\"],\n\"cells_extra_fields\":[\"prevInd\"],\n", c0names);
		r+="\"templates\":[\n";
		for(int i=0; i<g->cells.len; i++){
			TcellElem *t=g->cells[i];
			Tcell0 t0=*t;
			t0.redealCount=0;                       // never initialised by the C++ TcellElem constructor (garbage)
			S s=cell0Str(t0);
			s.pop_back();
			s+=fmt(",%d,%d,%d,%d]", t->w, t->h, t->repeat, t->lines);
			r+=(i?",\n":"")+s;
		}
		r+="\n],\n\"cells\":[\n";
		for(int i=0; i<board.cells.len; i++){
			r+=(i?",\n":"")+cell0Str(board.cells[i], board.cells[i].prevInd, 0, 0, 0, 1);
		}
		r+="\n],\n";
		r+="\"rules_text\":"+jstr(rulesText.c_str())+"\n}\n";
		writeFile(outDir+"\\rules\\"+base+".json", r);

		// ---- traces
		S traces;
		for(size_t si=0; si<sizeof(TRACE_SEEDS)/sizeof(*TRACE_SEEDS); si++){
			traces+=dumpTrace(gi, g, TRACE_SEEDS[si]);
		}
		writeFile(outDir+"\\traces\\"+base+".jsonl", traces);
		if(gi%20==0) fprintf(stderr, "game %d/%d done\n", gi, ng);
	}
	index+="\n]\n";
	writeFile(outDir+"\\index.json", index);
	fprintf(stderr, "done: %d games, %lld bytes, %d variant warnings, saveGameStat calls %d\n", ng, totalBytes, variantWarn, gd_saveGameStatCount);
	return 0;
}
