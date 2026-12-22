// SPDX-License-Identifier: GPL-3.0-or-later

#include "devices.h"

#include <Plasma/Applet>
#include <Plasma/PluginLoader>

QObject *Devices::drives()
{
    if (!m_drives) {
        if (Plasma::Applet *applet = Plasma::PluginLoader::self()->loadApplet(QStringLiteral("org.raye.devices"))) {
            applet->setParent(this);
            applet->init();
            // a stand-in made for an applet that is not there has none of it
            if (applet->metaObject()->indexOfProperty("hasDevices") >= 0)
                m_drives = applet;
            else
                delete applet;
        }
    }
    return m_drives;
}
