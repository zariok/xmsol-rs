// Shared declarations between stubs.cpp and main.cpp
#pragma once
#include <string>
extern std::wstring gd_rulesText;   // last text passed to the (fake) rules window
extern int gd_saveGameStatCount;    // calls to playerFile.saveGameStat
extern int gd_msgCount;             // calls to msg()/msglng() (XML parse errors etc.)
extern std::string gd_rulesDir;     // directory returned for "rules\\*.xml"
