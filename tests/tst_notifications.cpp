// SPDX-License-Identifier: GPL-3.0-or-later
#include "notifications.h"

#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>
#include <QSignalSpy>
#include <QQmlComponent>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class TestNotifications : public QObject
{
    Q_OBJECT
    const QString service = u"org.freedesktop.Notifications"_s;
    const QString path = u"/org/freedesktop/Notifications"_s;
    QDBusConnection bus = QDBusConnection::sessionBus();

    QDBusMessage call(const QString &method, const QVariantList &args = {})
    {
        auto msg = QDBusMessage::createMethodCall(service, path, service, method);
        msg.setArguments(args);
        return bus.call(msg, QDBus::Block, 3000);
    }
    uint notify(uint replaces, const QString &text, int timeout = 0, uchar urgency = 1)
    {
        const QStringList actions{u"default"_s, u"Open"_s, u"reply"_s, u"Reply"_s};
        const QVariantMap hints{{u"urgency"_s, QVariant::fromValue(urgency)}};
        QDBusReply<uint> reply = call(u"Notify"_s, {u"Chat"_s, replaces, u"chat"_s, text, u"body"_s, actions, hints, timeout});
        return reply.value();
    }

Q_SIGNALS:
    void closed(uint id, uint reason);
    void invoked(uint id, const QString &action);

private Q_SLOTS:
    void roundTrip()
    {
        QTemporaryDir dir;
        QVERIFY(dir.isValid());
        qputenv("XDG_STATE_HOME", dir.path().toUtf8());
        auto *model = Notifications::self();
        QQmlEngine engine;
        Notifications::registerViewAdapters(engine);
        QQmlComponent component(&engine);
        component.setData(R"(
            import QtQml
            import org.kde.notificationmanager as View
            QtObject {
                property View.Settings settings: View.Settings {}
                property View.Notifications notes: View.Notifications {
                    showExpired: true
                    showDismissed: true
                    showJobs: false
                    groupMode: View.Notifications.GroupDisabled
                    sortMode: View.Notifications.SortByDate
                }
                readonly property int count: notes.count
                readonly property bool quiet: settings.notificationsInhibitedUntil > new Date()
            }
        )", QUrl());
        QTRY_VERIFY(component.status() != QQmlComponent::Loading);
        QVERIFY2(component.isReady(), qPrintable(component.errorString()));
        QScopedPointer<QObject> view(component.create());
        QVERIFY(view);
        QVERIFY(qobject_cast<ActionCenterHistory *>(view->property("notes").value<QObject *>()));
        QVERIFY(qobject_cast<FocusSettings *>(view->property("settings").value<QObject *>()));
        QTRY_VERIFY(bus.interface()->isServiceRegistered(service).value());
        QDBusReply<QStringList> caps = call(u"GetCapabilities"_s);
        QVERIFY(caps.value().contains(u"actions"_s));
        QCOMPARE(call(u"GetServerInformation"_s).signature(), u"ssss"_s);
        QVERIFY(bus.connect(service, path, service, u"NotificationClosed"_s, this, SIGNAL(closed(uint,uint))));
        QVERIFY(bus.connect(service, path, service, u"ActionInvoked"_s, this, SIGNAL(invoked(uint,QString))));
        QSignalSpy closes(this, &TestNotifications::closed);
        QSignalSpy actions(this, &TestNotifications::invoked);
        const uint id = notify(0, u"First"_s);
        QVERIFY(id > 0);
        QCOMPARE(notify(id, u"Replacement"_s), id);
        QTRY_COMPARE(model->toast().value(u"summary"_s).toString(), u"Replacement"_s);
        QCOMPARE(model->rowCount(), 1);
        QCOMPARE(view->property("count").toInt(), 1);
        QCOMPARE(model->toast().value(u"actionNames"_s).toStringList(), QStringList({u"reply"_s}));
        QCOMPARE(model->unread(), 1);
        model->invoke(id, u"reply"_s);
        QTRY_COMPARE(actions.size(), 1);
        QCOMPARE(actions.first(), QVariantList({id, u"reply"_s}));
        QTRY_COMPARE(closes.size(), 1);
        QCOMPARE(closes.first(), QVariantList({id, 2u}));
        model->setUntil(QDateTime::currentDateTime().addSecs(60));
        QTRY_VERIFY(model->until().isValid());
        QVERIFY(view->property("quiet").toBool());
        const uint quiet = notify(0, u"Normal"_s);
        QTRY_COMPARE(model->unread(), 1);
        QVERIFY(model->toast().isEmpty());
        const uint critical = notify(0, u"Urgent"_s, 0, 2);
        QTRY_COMPARE(model->toast().value(u"id"_s).toUInt(), critical);
        QCOMPARE(call(u"CloseNotification"_s, {critical}).type(), QDBusMessage::ReplyMessage);
        QTRY_COMPARE(closes.size(), 2);
        QCOMPARE(closes.last(), QVariantList({critical, 3u}));
        model->markRead();
        QTRY_COMPARE(model->unread(), 0);
        model->setUntil({});
        QTRY_VERIFY(!model->until().isValid());
        const uint shortLived = notify(0, u"Brief"_s, 60);
        QTRY_COMPARE(closes.size(), 3);
        QCOMPARE(closes.last(), QVariantList({shortLived, 1u}));
        QTRY_VERIFY(model->toast().isEmpty());
        QCOMPARE(model->rowCount(), 2);
        QVERIFY(quiet > 0);
        model->clearAll();
        QTRY_COMPARE(model->rowCount(), 0);
        QTRY_COMPARE(closes.size(), 4);
    }
};

QTEST_GUILESS_MAIN(TestNotifications)
#include "tst_notifications.moc"
