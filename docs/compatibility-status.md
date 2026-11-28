# Compatibility status

This page deliberately separates evidence that is often blurred together.

| Area | macOS status |
|---|---|
| Build | Supported by CI on Apple silicon and Intel |
| App launch | Supported |
| Zenonia 3 discovery | Supported with a user-supplied decrypted IPA |
| Title/menu rendering | Working in the tested configuration |
| Standard/Low graphics gameplay | Playable in tested scenes; ongoing validation |
| High graphics gameplay | Working but performance-limited |
| Mouse/trackpad input | Supported through 480×320 guest-coordinate mapping |
| Controller mappings | Inherited from touchHLE; game-specific coverage varies |
| Full playthrough | Not yet claimed |
| Online services | Not guaranteed; original services may be unavailable |
| Save compatibility | Preserve backups; not guaranteed across every source version |

The public release is Mac-only. A separate modern-iPhone compatibility host has
been built and tested during development, but signing, installation, launch,
visible UI, controls, saves, and sustained gameplay are independent validation
steps. It is not included or promised by the Mac release.

When reporting progress, please say exactly which row was verified.
