// The file and the scripts of tst_plasmascript, apart because moc cannot read raw strings.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QString>

using namespace Qt::StringLiterals;

namespace
{
const auto plasmaFile = R"([Containments][1]
formfactor=0
lastScreen=0
plugin=org.kde.plasma.folder
wallpaperplugin=org.kde.image

[Containments][1][Wallpaper][org.kde.image][General]
Image=file:///old.png

[Containments][2]
formfactor=2
lastScreen=0
plugin=org.kde.panel
wallpaperplugin=org.kde.image

[Containments][2][Applets][5]
plugin=org.kde.plasma.systemtray

[Containments][2][Applets][5][General]
extraItems=a,b
)";
const auto settingsScript = uR"(const all = desktops();
for (let i = 0; i < all.length; ++i) {
    const d = all[i];
    d.wallpaperPlugin = "org.kde.image";
    d.currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
    d.writeConfig("Image", "file:///new%201.png");
    d.writeConfig("FillMode", 1);
}
)"_s;
const auto slideshowScript = uR"(for (var key in desktops()) { var d = desktops()[key];
d.wallpaperPlugin = 'org.kde.slideshow'; d.currentConfigGroup = ['Wallpaper', 'org.kde.slideshow', 'General'];
d.writeConfig('SlidePaths', ["/a, b", "/c"]); })"_s;
const auto panelScript = uR"(var p = panels()[0]; var w = p.widgets()[0]; w.currentConfigGroup = ["General"];
p.currentConfigGroup = ["Raye"];
print(JSON.stringify([panels().length, p.location, p.hiding, p.id, p.readConfig("Role", ""), w.type, w.configKeys, w.readConfig("extraItems")])))"_s;
const auto panelAnswer = uR"([1,"left","autohide",2,"","org.kde.plasma.systemtray",["extraItems"],"a,b"])"_s;
}
