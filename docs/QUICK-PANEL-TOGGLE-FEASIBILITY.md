# Quick Panel system toggle feasibility

Reviewed for ARCHYT 0.4.x before changing Quick Panel behavior. ARCHYT is currently a native Win32 executable without an MSIX/AppX package manifest.

| Toggle | Public Windows API | Capability / unpackaged fit | Can read status? | Decision |
| --- | --- | --- | --- | --- |
| Focus / Do Not Disturb | No supported public API was found to toggle the Windows Focus/notification state. | No capability can make an undocumented system toggle supported. | No supported status API identified for this use. | Keep opening Windows notification settings. |
| Hotspot | `Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager` can start/stop tethering and exposes `TetheringOperationalState`. | Requires the `wiFiControl` device capability in the app package manifest. Microsoft says `CreateFromConnectionProfile` fails when it is absent. ARCHYT is unpackaged and has no package manifest, so this API is not available under the current distribution model. | Yes, through `TetheringOperationalState`, if the manager can be created. | Keep opening Mobile Hotspot settings. Revisit only if ARCHYT adopts a package identity and declares the capability. |
| Nearby Sharing | No supported public API was found to directly toggle the Windows Nearby Sharing switch. | No applicable public capability/API identified. | No supported status API identified for this use. | Keep opening Cross-device settings. |
| Airplane mode | `Windows.Devices.Radios.Radio` controls individual radios (such as Wi-Fi and Bluetooth), not the Windows Airplane mode switch as a single system setting. | The namespace requires the `radios` device capability in an app package manifest. ARCHYT is unpackaged; adding this API would also not reliably implement Airplane mode because individual-radio changes are not equivalent to that Windows mode. | Individual radio states can be read with `GetRadiosAsync`; this is not Airplane mode status. | Keep opening Airplane mode settings. |

The current Quick Panel renders a status line only on medium/large tiles. For the four settings-only controls, that line will explicitly say “Open Windows Settings” / “Buka Pengaturan Windows”; activation continues to open the matching Windows Settings page. No system toggle state model is added because none of these controls will be implemented as a direct system toggle in this step.

## Microsoft references

- [Radio namespace and required `radios` capability](https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios?view=winrt-28000)
- [`Radio.SetStateAsync` and permission/system-policy behavior](https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radio.setstateasync?view=winrt-26100)
- [`Radio.GetRadiosAsync`, including desktop Win32 architecture behavior](https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radio.getradiosasync?view=winrt-26100)
- [NetworkOperatorTetheringManager and required `wiFiControl` capability](https://learn.microsoft.com/en-us/uwp/api/windows.networking.networkoperators.networkoperatortetheringmanager?view=winrt-26100)
- [`CreateFromConnectionProfile` fails without `wiFiControl`](https://learn.microsoft.com/en-us/uwp/api/windows.networking.networkoperators.networkoperatortetheringmanager.createfromconnectionprofile)
- [Windows app capability declarations and device capabilities](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations)
- [Windows Settings URI for Airplane mode and Mobile Hotspot](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings)
