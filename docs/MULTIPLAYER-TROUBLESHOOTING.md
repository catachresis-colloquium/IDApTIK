# Multiplayer troubleshooting

Known, reproduced failure modes of the multiplayer relay and launch path.
`launcher.sh` is the sole player-facing entry point and runs the Bevy GUI;
`idaptik-netplay` remains a direct TUI/verifier binary rather than the
player-facing launcher target. Add to this file when a new failure is
confirmed; don't speculate about ones that haven't been hit.

## Current security restriction: test relay is local-only

The launcher uses Burble's offline-capable **test** environment, which carries
test-only secrets and legacy guest/role joins without secure exclusive-seat
admission. It must not be exposed on a LAN, tailnet, or the public internet.
The host relay therefore binds **127.0.0.1 only**, refuses to reuse an
unverified listener, and prints **READY FOR LOCAL JOINER ONLY**. A second
player must run on the same computer. Do **not** forward this port.
The `just loopback-check` and Evil Weevil relay gates enforce the same
boundary for their throwaway test relays: they force the loopback bind
themselves and refuse to reuse an already-answering unknown listener, so
a root HTTP 200 is never treated as session readiness. Remote play is
only the authenticated private profile below; the legacy guest identity
is refused for any non-loopback endpoint. Issue #211 stays open until
that private two-computer scenario is verified end to end and Burble's
session-fabric guarantees (metadatastician/burble#254) are conformance-
tested — a green loopback gate alone does not close it.

## Two computers on a private network

The operator runs the pinned Burble production game host on a private
interface. Both computers must resolve the same host name and trust its issuer.
Use a host certificate for that name and a separate client-authentication
certificate for each player. Players keep their private keys. Give the operator
the public certificates and send each player only their own generated invite.
The operator command and environment are in the
[Burble private host guide](https://github.com/metadatastician/burble/blob/8af6b0e27cce62670b83622ef159681f52b1a010/docs/developer/private-game-host.adoc).

For repeat play in the terminal or graphical client, enrol once on each device. Supply the already
trusted host and that device's certificate and key. The profile contains paths.

```sh
idaptik-netplay pair player.json --url wss://game.example.internal:4443/voice/websocket \
  --role hacker --tls-ca host-ca.pem --tls-cert player.pem --tls-key player.key
idaptik-netplay play player.json
```

Run the second command again for a new mission or a supported reconnect.
The host assigns the role on each fresh roster. An ambiguous assignment can
be selected with `play player.json --session NAME`. Renew the device's
certificate when its trust expires. Each interactive seat presses Enter in
the lobby. The mission clock begins at the same logical tick after both
clients acknowledge the two current Ready decisions. Network latency may
affect when each screen displays that tick. Scripted fixtures start without
a keyboard and use the existing protocol.

If both paired clients close in the lobby, reopen both profiles. Each seat
confirms Ready again in the same mission. After play begins, keep one client
open when the other reconnects. If both processes lose the running game,
the client reports that it needs a running checkpoint. The operator can
then open a fresh mission for the same paired devices.

After pairing, launch the graphical seats with `./launcher.sh --paired player.json`
or `idaptik-bevy --paired player.json`. Add `--session NAME` to select among
concurrent missions. Pair with the same operating system that runs the game so
the certificate paths in the profile are meaningful there. Each seat presses
Enter in its own lobby. A pre-start reconnection requests fresh acknowledgements from both seats.
A paused terminal shows PAUSED beside its clock. Either seat can resume with
one Tab after reconnecting. The hacker terminal shows the local step at which it
sampled a pivot or uplink. Both seats see the resulting pivot, hold or refusal
in the mission log. An input received during a pause costs no bandwidth and
must be retried after resume. The mission records player movement through a
door separately from an automatic rescue and records physical extraction with
the exit method and whether the agent carried the contact note.

Run `just paired-lobby-check` on Linux with util-linux `script`, OpenSSL and
the pinned Burble checkout to exercise two real terminal clients, both private
protocols, pre-start loss, and recovery while paused. It uses disposable
loopback credentials and a short mission.

For an explicit invitation, set the expected endpoint independently on each computer.
For a session named `mission`, the infiltrator starts the GUI with

```sh
./launcher.sh --private-join wss://game.example.internal:4443/voice/websocket \
  infiltrator mission /private/infiltrator.json /private/host-ca.pem \
  /private/infiltrator.pem /private/infiltrator.key
```

The second player uses `hacker` and their own invite, certificate and key.
Both use the same game revision. The foreground window shows the hello wait,
connection, loss and recovery. After a disconnect, repeat the same command
with `--rejoin` while the other player is still waiting. Store the invitation
in a writable, private directory. A rotating credential is saved beside it.
If the host restarts, or both players exit before a run exists to recover,
the operator provisions a fresh session and invites.

Native Windows players can run `idaptik-bevy.exe --join game.example.internal
--url wss://game.example.internal:4443/voice/websocket --role hacker
--session mission --invite INVITE --tls-ca CA --tls-cert CERT --tls-key KEY`
from the repository root. Supply Windows file paths. Under WSL2 NAT, host on
a reachable private interface, such as the server's Tailscale address. If SSH
provides the route, forward only the production TLS port and preserve the
certificate name and port in the configured endpoint. Keep the legacy test
relay on loopback.

For a two-computer check, record the game revision, OS and role on
each computer, the status each window shows on joining, and what each shows
when one player disconnects and rejoins. Keep invites and credentials private.

To verify the same network path with a repeatable game, provision a fresh
session and invites. From the repository root on each computer, set
`role=infiltrator` or `role=hacker`. Use a fresh output path for each attempt.

```sh
cargo run --locked -p idaptik-net --bin idaptik-netplay -- \
  --url wss://game.example.internal:4443/voice/websocket --session mission \
  --role "$role" --invite "/private/$role.json" --tls-ca /private/host-ca.pem \
  --tls-cert "/private/$role.pem" --tls-key "/private/$role.key" \
  --script fixtures/session_relay/live_script.json --join-timeout-ms 120000 \
  --rejoin-window-ms 120000 --out "$role-result.json"
```

Both terminals should report `"status":"completed"` and
`"peer_digest_match":true`. Each seat writes its result after confirming that
the peer sent the same event-log digest. A missing or different digest, a join
timeout or an expired reconnect window yields an error. Compare the two result
files byte for byte to check the debrief and final snapshot as well.

To run the acceptance check, use `just private-session-check` with
the pinned Burble checkout in `../burble`. To give each client its own network
namespace, set `IDAPTIK_PRIVATE_CLIENT_IMAGE` to a local Linux image with a
compatible glibc and `IDAPTIK_PRIVATE_TEST_BIND` to a private IP reachable
from those containers. The check verifies both peer digests and compares both
players' recovered artifacts with the headless reference.

### Private sessions using Burble 0.8

For a host provisioned with the journal enabled, use the same commands and
credentials with the independently confirmed endpoint
`wss://game.example.internal:4443/session/websocket`. The private launcher, GUI
and scripted verifier select the adapter from the invitation and check the
host's negotiated version, tier, format, capacity, epoch and roster revision.
A JSON invitation continues to use `/voice/websocket`.

Burble confirms committed sends and can replay bytes after a lost reply.
The recipient confirms delivery of each record. IDApTIK marks the peer's final
digest applied only after comparing it with its own event log. Simulation ticks,
commit watermarks and survivor-generated resync snapshots still belong to the
game. The two-seat gate exercises both private profiles. After a host restart,
a recovered transport journal is available to its application. The current game
clients require a fresh session if the host and both live connections were lost.

## Windows blocks the multiplayer helper before a client starts

Native Windows multiplayer starts each seat through
`scripts/start-windows-client.ps1`, so it needs permission to run that file
under the machine's approved PowerShell policy. The launcher first invokes
the helper's `-PolicyCheck` parameter set through ordinary `-File` execution.
That probe returns before creating a process or writing a PID record. Windows
itself checks execution policy, signature trust, downloaded-file markings and
any application controls; an empty or failed probe blocks launch.

`Restricted` policy does not allow script files. `AllSigned` requires a valid
signature from a trusted publisher, and `RemoteSigned` also requires signing
for files Windows identifies as downloaded. Follow your administrator's
approved signing and execution policy for this exact helper. A properly
approved signed helper continues through the same `-File` path. The launcher
does not change policy, unblock downloads, import trust certificates, or move
the helper body into inline commands. The Linux/WSL client remains available
through the normal launcher when its display prerequisites are met.

On failure, the diagnostic prints the effective policy and PowerShell's actual
error. A signature or application-control error can still occur under a policy
that generally permits scripts; the policy name alone is not an authorization
decision. See Microsoft's
[execution-policy reference](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_execution_policies?view=powershell-5.1)
and [script-signing guidance](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_signing?view=powershell-5.1).

## A peer cannot join even though the relay is up

### The shared address is unreachable (WSL2 NAT)

A default WSL2 NAT address belongs to the VM. The second computer needs a
route to the private host's certificate name. Check the host's bind address,
name resolution from both computers and the port in the issued invitation.
WSL2 mirrored networking can use the host's LAN interface.

## The GUI does not open

Run the player-facing diagnostic before retrying:

```sh
./launcher.sh --doctor
```

The interactive menu also exposes **Diagnostics and safe repair**. Fatal
display faults stop before either the relay or GUI starts, so repeated retries
cannot accumulate invisible windows or misleading multiplayer sessions. Open
the friendly decision flow with `./launcher.sh --flowdiags`; it uses the
Windows browser under WSL and does not depend on WSLg working.

### WSLg shows `[WARN: COPY MODE]`

This title prefix comes from WSLg, not the game. It means WSLg has fallen back
from its shared-memory VAIL window transport to RAIL pixel copying. A confirmed
failure can leave a penguin taskbar item that cannot be restored/maximised and
can force Bevy onto the slow llvmpipe renderer.

The launcher checks both `/mnt/shared_memory` and the current WSLg Weston boot
log. If the mount is missing or Weston reports `rdp_allocate_shared_memory`
with an input/output error, a WSL-hosted Bevy window is unsafe. When Windows
interop, the `x86_64-pc-windows-gnu` Rust target, and the MinGW linker are
available, the launcher automatically builds and starts a native Windows Bevy
client instead. The Phoenix relay remains in WSL; the
local Windows client reaches that relay through `127.0.0.1`. The current
test profile does **not** advertise a tailnet address for remote players.

If that fallback is unavailable, launch remains blocked. From Windows
PowerShell as Administrator run:

```powershell
wsl --update
wsl --shutdown
```

Reopen the distribution and rerun `./launcher.sh --doctor`. Restart Windows if
Copy Mode remains. Do not manually create `/mnt/shared_memory`: that can hide
the symptom without restoring WSLg's host-backed transport.

### The WSLg window opens and dies immediately

Reproduced on this machine: Bevy selected the NVIDIA adapter with the `gl`
backend and then failed during presentation with

```
Fallback system failed to choose present mode.
This is a bug. Mode: Fifo, Options: []
```

(or `EGL: DRI2: failed to load driver`), well before any game logic ran. This
is a WSLg surface/present-mode failure, not a game bug. Changing the present
mode does not fix an empty capability list, and the GL override environment
variables should not be treated as the fix. Hardware detection succeeding
(`glxinfo` reporting D3D12/NVIDIA) proves only the OpenGL path: wgpu may still
land on llvmpipe.

The route that works is the native Windows client, which bypasses WSLg
entirely. It was previously reachable only by exporting
`IDAPTIK_CLIENT_PLATFORM=windows` before running the launcher; it is now a
first-class flag:

```sh
./launcher.sh --solo --windows-client
```

The flag composes with `--host`, `--join` and `--auto`. Interop is discovered
at `/mnt/c/Windows/System32`, so `cmd.exe` does not need to be on `PATH`, and it
is proved by running `cmd.exe`, so a WSL config with interop disabled is not
mistaken for a working one. Provision the cross-toolchain once with:

```sh
just windows-client-deps
```

When the solo client dies during surface setup, the launcher now says so and
prints this exact command instead of repeating the same launch.

### Which renderer did I actually get?

Readiness is not evidence about the renderer. Since 0.5.0 the launcher prints
the `AdapterInfo` line Bevy logs when it chooses an adapter, for example:

```
renderer: NVIDIA GeForce RTX 4070 Laptop GPU (Vulkan)
```

and labels software adapters (`llvmpipe`, `softpipe`, `SwiftShader`, `WARP`) as
a warning. `./launcher.sh --status` prints the same line for the last run, and
`./launcher.sh --doctor` reports both the OpenGL renderer and the adapter Bevy
selected, which can disagree.

Missing audio and software rendering are reported separately as degradations;
they do not block play. `./launcher.sh --repair` installs pinned repository
toolchains and explains host-level WSL recovery, but intentionally
cannot restart WSL or alter Windows GPU drivers from inside the session.

## Host/join readiness choreography

The host must not start the second **local** player until the launcher prints
`READY FOR LOCAL JOINER ONLY`. This means startup diagnostics and the Bevy
build have completed, and the loopback test relay has answered. It does **not**
claim authenticated remote-seat admission, application delivery or a durable
journal. The other player may join on the same computer through
`127.0.0.1:PORT`. Remote addresses must not be shared or port-forwarded.

The local joiner performs its own checks and probes the exact loopback port.
Both the launcher and internal runtime reject remote targets before connecting;
`localhost` is normalised to `127.0.0.1`, so no DNS answer can redirect it.
An HTTP answer establishes reachability only, not an authenticated or exclusive
seat. Offline machines and WSL2 NAT do not need Tailscale for this profile.
It prints `READY — JOINING HOST NOW` only after the local build and relay
probe. A cross is blocking; a warning is a disclosed degradation.

The main launcher builds and starts Bevy in the background. It reports the
startup log location when launching; by default this is
`$XDG_STATE_HOME/idaptik/seats/ROLE/game.log` (or
`$HOME/.local/state/idaptik/seats/ROLE/game.log`), where `ROLE` is `solo`,
`infiltrator` or `hacker`. Each seat has its own PID and readiness records,
so starting the other local client does not overwrite the host. `--status`
reports all three slots; `--stop` stops all tracked clients and the relay.
Native Windows clients are tracked by the exact PID returned by
`Start-Process`, never by the first matching executable name. Check a log with:

```sh
tail -50 "${XDG_STATE_HOME:-$HOME/.local/state}/idaptik/seats/hacker/game.log"
```

Run `./launcher.sh --status` to distinguish a slow first build from a process
that has exited, and `./launcher.sh --stop` to stop both the GUI and a relay
started by the host path.

## Legacy direct TUI use

The `idaptik-netplay --interactive` binary still has a 15-second default join
timeout and uses terminal raw mode. Those behaviours apply only when invoking
that binary directly; the player launcher never selects it. If a direct TUI run
leaves the terminal in raw/alternate-screen state, type `reset` (even blind)
or open another terminal and stop `idaptik-netplay`.
