// The events of Raye Calendar for the calendar over the clock.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <qqmlregistration.h>

class Agenda : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

    // Raye Calendar is installed
    Q_PROPERTY(bool available READ available CONSTANT)

public:
    using QObject::QObject;

    bool available() const;
    // both days included, as yyyy-MM-dd; the answer comes as ready
    Q_INVOKABLE void ask(const QString &from, const QString &to);

Q_SIGNALS:
    void ready(const QString &json);

private:
    // only the last month asked for may answer
    quint64 m_ticket = 0;
};
