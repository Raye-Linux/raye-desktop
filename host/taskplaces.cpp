// SPDX-License-Identifier: GPL-3.0-or-later

#include "taskplaces.h"

TaskPlaces::TaskPlaces(QObject *parent)
    : QObject(parent)
{
}

void TaskPlaces::tell(const QStringList &windows, QQuickItem *button) const
{
    Q_UNUSED(windows);
    Q_UNUSED(button);
}
