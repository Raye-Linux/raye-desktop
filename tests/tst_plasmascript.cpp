// Plasma's desktop scripts, as Raye Settings and plasma-apply-wallpaperimage
// write them, on a copy of Plasma's file.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "plasmascript.h"

#include <KConfig>
#include <KConfigGroup>

#include <QTemporaryDir>
#include <QTest>

#ifndef Q_MOC_RUN
#include "plasmascripts.h"
#endif

using namespace Qt::StringLiterals;

class TestPlasmaScript : public QObject
{
    Q_OBJECT

    QTemporaryDir m_dir;
    QString m_file;

    QByteArray bytes() const
    {
        QFile f(m_file);
        return f.open(QIODevice::ReadOnly) ? f.readAll() : QByteArray();
    }

private Q_SLOTS:
    void init()
    {
        m_file = m_dir.filePath(u"appletsrc"_s);
        QFile f(m_file);
        QVERIFY(f.open(QIODevice::WriteOnly)); // empties it
        f.write(plasmaFile);
    }

    void settingsPicture()
    {
        const auto r = PlasmaScript::run(settingsScript, m_file, {});
        QVERIFY2(r.ok, qPrintable(r.output));
        const KConfig config(m_file, KConfig::SimpleConfig);
        const KConfigGroup all = config.group(u"Containments"_s);
        const KConfigGroup g = all.group(u"1"_s).group(u"Wallpaper"_s).group(u"org.kde.image"_s).group(u"General"_s);
        QCOMPARE(g.readEntry("Image"), u"file:///new%201.png"_s);
        QCOMPARE(g.readEntry("FillMode", 0), 1);
        // the panel is not a desktop
        QVERIFY(!all.group(u"2"_s).hasGroup(u"Wallpaper"_s));
        QCOMPARE(all.group(u"2"_s).group(u"Applets"_s).group(u"5"_s).group(u"General"_s).readEntry("extraItems"), u"a,b"_s);
    }

    void slideshowWritesAList()
    {
        const auto r = PlasmaScript::run(slideshowScript, m_file, {});
        QVERIFY2(r.ok, qPrintable(r.output));
        const KConfig config(m_file, KConfig::SimpleConfig);
        const KConfigGroup desktop = config.group(u"Containments"_s).group(u"1"_s);
        QCOMPARE(desktop.readEntry("wallpaperplugin"), u"org.kde.slideshow"_s);
        QCOMPARE(desktop.group(u"Wallpaper"_s).group(u"org.kde.slideshow"_s).group(u"General"_s).readEntry("SlidePaths", QStringList()),
                 (QStringList{u"/a, b"_s, u"/c"_s}));
    }

    void readsThePanel()
    {
        const QByteArray before = bytes();
        const auto r = PlasmaScript::run(panelScript,
                                         m_file, {u"left"_s, u"autohide"_s, 40});
        QVERIFY2(r.ok, qPrintable(r.output));
        QCOMPARE(r.output, panelAnswer);
        QCOMPARE(bytes(), before);
    }

    void placesTheTaskbar()
    {
        const QByteArray before = bytes();
        const auto r = PlasmaScript::run(u"var p = panels()[0]; p.location = 'left'; p.hiding = 'autohide'; p.height = 56;"
                                         "print(panels()[0].location)"_s, m_file, {});
        QVERIFY2(r.ok, qPrintable(r.output));
        QCOMPARE(r.output, u"left"_s);
        QCOMPARE(r.taskbar, (PlasmaScript::Taskbar{u"left"_s, u"autohide"_s, 56}));
        QCOMPARE(bytes(), before);
    }

    void aScriptThatStopsChangesNothing_data()
    {
        QTest::addColumn<QString>("end");
        QTest::newRow("adds to the panel") << u"panels()[0].addWidget('x')"_s;
        QTest::newRow("no such edge") << u"panels()[0].location = 'top'; panels()[0].location = 'middle'"_s;
        QTest::newRow("no such height") << u"panels()[0].height = 4000"_s;
        QTest::newRow("removes") << u"panels()[0].widgets()[0].remove()"_s;
        QTest::newRow("unknown call") << u"new Panel"_s;
        QTest::newRow("does not parse") << u"if ("_s;
        QTest::newRow("never ends") << u"for (;;) {}"_s;
    }
    void aScriptThatStopsChangesNothing()
    {
        QFETCH(QString, end);
        const QByteArray before = bytes();
        const auto r = PlasmaScript::run(u"desktops()[0].writeConfig('a', 'b');\n"_s + end, m_file, {}, 300);
        QVERIFY(!r.ok);
        QVERIFY(!r.output.isEmpty());
        QCOMPARE(r.taskbar, PlasmaScript::Taskbar());
        QCOMPARE(bytes(), before);
    }

    void neverMakesPlasmasFile()
    {
        QTemporaryDir config;
        const QString plasma = config.filePath(u"plasma-org.kde.plasma.desktop-appletsrc"_s);
        QCOMPARE(PlasmaScript::settingsFile(config.path()), QString());
        const QString own = PlasmaScript::settingsFile(config.path(), true);
        QVERIFY(own != plasma);
        QVERIFY(!QFile::exists(plasma));
        const auto r = PlasmaScript::run(u"print(desktops().length, panels()[0].widgets('org.raye.taskbar').length)"_s, own, {});
        QCOMPARE(r.output, u"1 1"_s);
        QVERIFY(QFile::copy(m_file, plasma));
        QCOMPARE(PlasmaScript::settingsFile(config.path()), plasma);
    }
};

QTEST_GUILESS_MAIN(TestPlasmaScript)
#include "tst_plasmascript.moc"
