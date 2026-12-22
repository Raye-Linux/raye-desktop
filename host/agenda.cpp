// SPDX-License-Identifier: GPL-3.0-or-later

#include "agenda.h"

#include <QFileInfo>
#include <QProcess>

bool Agenda::available() const
{
    return QFileInfo(QStringLiteral(RAYE_CALENDAR_TOOL)).isExecutable();
}

void Agenda::ask(const QString &from, const QString &to)
{
    if (!available())
        return;
    auto *tool = new QProcess(this);
    const quint64 ticket = ++m_ticket;
    connect(tool, &QProcess::finished, this, [this, tool, ticket](int code, QProcess::ExitStatus status) {
        if (ticket == m_ticket && status == QProcess::NormalExit && code == 0)
            Q_EMIT ready(QString::fromUtf8(tool->readAllStandardOutput()));
        tool->deleteLater();
    });
    connect(tool, &QProcess::errorOccurred, tool, &QObject::deleteLater);
    tool->start(QStringLiteral(RAYE_CALENDAR_TOOL), {QStringLiteral("agenda"), from, to});
}
