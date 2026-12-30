// The menu of the drives button.
// SPDX-License-Identifier: GPL-3.0-or-later
#include "devices.h"

#include <QJsonDocument>
#include <QTest>

using namespace Qt::StringLiterals;

class TestDevices : public QObject
{
    Q_OBJECT
private Q_SLOTS:
    void menu()
    {
        const QJsonArray devices = QJsonDocument::fromJson(R"([
            {"id": "/d/1", "kind": "usbDrive", "size": 8000000000, "volumes": [
                {"id": "/v/1", "name": "MUSIC", "size": 1, "path": "/media/MUSIC"},
                {"id": "/v/2", "name": "", "size": 2000000000, "path": "/media/x"},
                {"id": "/v/3", "name": "OFF", "size": 1, "path": ""}]},
            {"id": "/d/2", "kind": "memoryCard", "size": 0, "volumes": [
                {"id": "/v/4", "name": "PHOTOS", "size": 1, "path": "/media/PHOTOS"}]}])").array();
        QStringList seen;
        for (const QVariant &row : Devices::menuRows(devices)) {
            const QVariantMap r = row.toMap();
            seen << r[u"kind"_s].toString() + u' ' + r[u"udi"_s].toString() + u' ' + r[u"text"_s].toString();
        }
        QCOMPARE(seen.size(), 6);
        QCOMPARE(seen.at(0), u"eject /d/1 Eject MUSIC"_s);
        QCOMPARE(seen.at(1), u"open /v/1 Open MUSIC in Files"_s);
        QVERIFY(seen.at(2).startsWith(u"open /v/2 Open 1.9"_s) || seen.at(2).startsWith(u"open /v/2 Open 2"_s));
        QCOMPARE(seen.at(3), u"separator  "_s);
        QCOMPARE(seen.at(4), u"eject /d/2 Eject PHOTOS"_s);
        QCOMPARE(seen.at(5), u"open /v/4 Open in Files"_s);
        QCOMPARE(Devices::menuRows(devices).at(4).toMap()[u"detail"_s].toString(), u"Memory card"_s);
        QVERIFY(Devices::menuRows({}).isEmpty());
    }
};

QTEST_GUILESS_MAIN(TestDevices)
#include "tst_devices.moc"
