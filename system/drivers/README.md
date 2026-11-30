# drivers — one crate and one manifest per driver

A driver is an ordinary component. It receives a device handle, its interrupts, a
DMA mapping and a control channel from the device manager; it publishes versioned
service endpoints on its place. A crash is a restart; its clients reconnect through
the endpoint they already hold.

Each driver's manifest **declares the devices it binds** (vendor, device, class, ACPI
ID). The topology is a function of manifests, never of bus scan order.

| Crate             | Binds / serves                                         | Milestone |
|-------------------|--------------------------------------------------------|-----------|
| `bus-pci`         | the PCI bus: enumeration, BARs, MSI-X allocation        | M1        |
| `virtio`          | virtio block, network, GPU, input, console, RNG         | M1        |
| `nvme`            | NVMe: per-core queue pairs                              | M2        |
| `xhci`            | xHCI host stack and USB HID (keyboards, mice)           | M2        |
| `display-intel`   | Intel display controllers: modes, planes, vblank, colour| M4        |

Planned, not yet present: `ahci`, `hda`, `net-intel`, `net-realtek`, `display-amd`,
`ps2`, `usb-audio`. Few driver crates exist, and the 2026 ones are young and single-vendor
(`ahci-driver`, `nvme-driver`, `eth-intel`, `ixgbe-driver`): each is evaluated before anything
is written. A PC xHCI host stack has no reusable crate at all
(`docs/research/08-building-blocks.md`, verification B10). Register-level code is ported and
the structure is Soliton's.
