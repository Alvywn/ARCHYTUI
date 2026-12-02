# World Clock: feasibility

## Decision

Use the documented Windows Runtime `Windows.Globalization.Calendar` API. Its timezone-aware constructor and `ChangeTimeZone` accept IANA Time Zone Database identifiers, and the Calendar exposes local date/time fields and whether DST applies. ARCHYT already depends on the Windows SDK projection, so this adds no crate or network data source.

The API choice avoids maintaining an IANA-to-Windows registry mapping and yearly DST rules in the application. The platform wrapper will accept UTC instants and zone IDs; `nacre-core` owns the zone catalog, legacy-name mapping, sorting, label formatting, and UTC/calendar arithmetic. Calendar objects are cached per UI thread and zone to avoid per-second activation churn.

## API review

| Candidate | Finding | Decision |
| --- | --- | --- |
| `GetDynamicTimeZoneInformation` + `GetTimeZoneInformationForYear` + `SystemTimeToTzSpecificLocalTime` | Public Win32 API, but its structures identify Windows time zones. A reliable IANA mapping and dynamic rule handling would add another maintained mapping layer. | Not selected. |
| `Windows.Globalization.Calendar` | Public WinRT API. Microsoft documents the timezone argument as an IANA ID and documents calendar date/time conversion. | Selected. No package capability or extra dependency is introduced by this feature. |

References:

- [Calendar constructors](https://learn.microsoft.com/en-us/uwp/api/windows.globalization.calendar.-ctor)
- [Calendar.ChangeTimeZone](https://learn.microsoft.com/en-us/uwp/api/windows.globalization.calendar.changetimezone)
- [Calendar class](https://learn.microsoft.com/en-us/uwp/api/windows.globalization.calendar)
- [GetTimeZoneInformationForYear](https://learn.microsoft.com/en-us/windows/win32/api/timezoneapi/nf-timezoneapi-gettimezoneinformationforyear)

## Limits

The API uses the timezone database available on the Windows installation. Tests with fixed timestamps verify representative rules on the test machine; actual widget rendering and behavior after Windows timezone database updates still need manual Windows verification.
