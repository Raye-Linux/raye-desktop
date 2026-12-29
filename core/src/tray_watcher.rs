//! Native StatusNotifier registry. Each registration belongs to the sender
//! and ends when either its well-known name or its connection goes away.
use zbus::{
    fdo, message::Header, names::BusName, object_server::SignalEmitter, zvariant::ObjectPath,
    Connection,
};

#[derive(Default)]
pub struct Watcher {
    items: Vec<(String, String)>,
    hosts: Vec<(String, String)>,
}

async fn owner(bus: &Connection, header: &Header<'_>, name: &str) -> fdo::Result<String> {
    let name =
        BusName::try_from(name).map_err(|_| fdo::Error::InvalidArgs("Invalid bus name".into()))?;
    let owner = fdo::DBusProxy::new(bus).await?.get_name_owner(name).await?;
    if header.sender().map(|s| s.as_str()) != Some(owner.as_str()) {
        return Err(fdo::Error::AccessDenied(
            "Register only your own name".into(),
        ));
    }
    Ok(owner.to_string())
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(
        &mut self,
        service: &str,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] to: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let (name, path) = if service.starts_with('/') {
            ObjectPath::try_from(service)
                .map_err(|_| fdo::Error::InvalidArgs("Invalid item path".into()))?;
            let sender = header
                .sender()
                .ok_or_else(|| fdo::Error::InvalidArgs("Missing sender".into()))?;
            (sender.as_str(), service)
        } else {
            (service, "/StatusNotifierItem")
        };
        let sender = owner(bus, &header, name).await?;
        let key = format!("{name}{path}");
        if !self.items.iter().any(|(k, _)| k == &key) {
            self.items.push((key.clone(), sender));
            self.registered_status_notifier_items_changed(&to).await?;
            Self::status_notifier_item_registered(&to, &key).await?;
        }
        Ok(())
    }

    async fn register_status_notifier_host(
        &mut self,
        service: &str,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] to: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let sender = owner(bus, &header, service).await?;
        if !self.hosts.iter().any(|(name, _)| name == service) {
            self.hosts.push((service.into(), sender));
            if self.hosts.len() == 1 {
                self.is_status_notifier_host_registered_changed(&to).await?;
            }
            Self::status_notifier_host_registered(&to).await?;
        }
        Ok(())
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.iter().map(|(key, _)| key.clone()).collect()
    }
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        !self.hosts.is_empty()
    }
    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(to: &SignalEmitter<'_>, key: &str)
        -> zbus::Result<()>;
    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        to: &SignalEmitter<'_>,
        key: &str,
    ) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn status_notifier_host_registered(to: &SignalEmitter<'_>) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn status_notifier_host_unregistered(to: &SignalEmitter<'_>) -> zbus::Result<()>;
}

impl Watcher {
    pub async fn lost(
        &mut self,
        name: &str,
        old: &str,
        to: &SignalEmitter<'_>,
    ) -> zbus::Result<()> {
        let mut gone = Vec::new();
        self.items.retain(|(key, sender)| {
            if sender == old && (sender == name || key.split('/').next() == Some(name)) {
                gone.push(key.clone());
                false
            } else {
                true
            }
        });
        if !gone.is_empty() {
            self.registered_status_notifier_items_changed(to).await?;
            for key in gone {
                Self::status_notifier_item_unregistered(to, &key).await?;
            }
        }
        let count = self.hosts.len();
        self.hosts
            .retain(|(host, sender)| sender != old || (sender != name && host != name));
        if count != self.hosts.len() {
            if self.hosts.is_empty() {
                self.is_status_notifier_host_registered_changed(to).await?;
            }
            Self::status_notifier_host_unregistered(to).await?;
        }
        Ok(())
    }
}
