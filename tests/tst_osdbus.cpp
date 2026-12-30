// The displays other programs ask Plasma for are ours to answer: with the same
// arguments, or D-Bus refuses the call and nothing shows.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#include "shellbus.h"

#include <QMetaMethod>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class TestOsdBus : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    // org.kde.osdService of Plasma 6.6, as introspected
    void theCallsAreThoseOfPlasma()
    {
        for (const char *call : {"brightnessChanged(int)", "screenBrightnessChanged(int,QString,QString,int,QRect)", "keyboardBrightnessChanged(int)",
                                 "volumeChanged(int)", "volumeChanged(int,int)", "microphoneVolumeChanged(int)",
                                 "mediaPlayerVolumeChanged(int,QString,QString)", "kbdLayoutChanged(QString)", "virtualDesktopChanged(QString)",
                                 "touchpadEnabledChanged(bool)", "wifiEnabledChanged(bool)", "bluetoothEnabledChanged(bool)", "wwanEnabledChanged(bool)",
                                 "virtualKeyboardEnabledChanged(bool)", "powerManagementInhibitedChanged(bool)", "powerProfileChanged(QString)",
                                 "showText(QString,QString)"})
            QVERIFY2(OsdBus::staticMetaObject.indexOfSlot(call) >= 0, call);
    }

    void anAppKeepsTheScreenOnUntilTheLastOneIsDone()
    {
        QTemporaryDir dir;
        const QString awake = dir.path() + u"/awake"_s;
        QVERIFY(QFile(awake).open(QIODevice::WriteOnly)); // of a shell that crashed
        ScreenSaverBus bus(dir.path());
        QVERIFY(!QFile::exists(awake));
        QSignalSpy changed(&bus, &ScreenSaverBus::awakeChanged);
        const uint film = bus.Inhibit(u"film"_s, u"plays"_s);
        const uint call = bus.Inhibit(u"call"_s, u"on"_s);
        QVERIFY(film != call && QFile::exists(awake));
        bus.UnInhibit(film);
        QVERIFY(QFile::exists(awake));
        bus.UnInhibit(call);
        bus.UnInhibit(call);
        QVERIFY(!QFile::exists(awake));
        QCOMPARE(changed.count(), 2);
        QVERIFY(!bus.GetActive());
        QVERIFY(QFile(dir.path() + u"/locked"_s).open(QIODevice::WriteOnly));
        QVERIFY(bus.GetActive());
    }

    void aLevelOrAText()
    {
        OsdBus bus;
        QSignalSpy told(&bus, &OsdBus::told);
        bus.screenBrightnessChanged(60, u"a"_s, u"Screen"_s, 0, QRect(1280, 0, 1024, 768));
        QCOMPARE(told.last().at(1), QVariant(60));
        QCOMPARE(told.last().at(2).toRect(), QRect(1280, 0, 1024, 768));
        bus.touchpadEnabledChanged(false);
        QCOMPARE(told.last().at(1), QVariant(u"Touchpad Off"_s));
        bus.mediaPlayerVolumeChanged(0, u"Player"_s, u"player"_s);
        QCOMPARE(told.last().at(1), QVariant(u"Player Muted"_s));
        const auto before = told.count();
        bus.powerProfileChanged(u"unknown"_s);
        QCOMPARE(told.count(), before);
    }
};

QTEST_GUILESS_MAIN(TestOsdBus)
#include "tst_osdbus.moc"
