# US retail disc (`GG4E08`)

Capsule reads revision 0 in English from `afs_data.afs` and `poq_adx_usa.afs`.
The [US profile](gg4e08.toml) uses addresses in the US executable. Both full
import and Vita campaign loading check the DOL header and sections against
`executable_sha256`. Other executables, including patched builds with the same
disc ID, are unsupported. This check does not verify the entire disc.

For Vita, use a build containing this profile. On the host, run these commands
from the repository root with your own image and an output path outside the
repository:

```sh
cargo run --release --locked -p capsule_vita -- prepare /path/to/game.iso /path/to/battle.cvdata
cargo run --release --locked -p capsule_vita -- check /path/to/game.iso /path/to/battle.cvdata
```

Use that image and its matching `battle.cvdata` together in `ux0:data/capsule/`.
Regenerate the cache when changing editions.
