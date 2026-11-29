use phone_sdk::{AppLifecycle, AppRegistration};

pub fn registration() -> AppRegistration {
    AppRegistration::builtin(phone_domain::AppId::Camera, crate::view)
        .with_activation(crate::activate)
        .with_lifecycle(|context, event| {
            if matches!(
                event,
                AppLifecycle::Deactivated
                    | AppLifecycle::Suspended
                    | AppLifecycle::Closing
                    | AppLifecycle::Reset
            ) {
                context.vm.request(phone_state::HostRequest::StopCamera);
            }
        })
}
