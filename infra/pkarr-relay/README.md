# pkarr.datum.day and relay.datum.day

One Scaleway DEV1-S (fr-par-1, Debian 13), declared in `tofu/` and set up by `cloud-init.yaml`:

- **pkarr.datum.day**: `iroh-dns-server`, which keeps each account's sign-in record for a year (n0's keeps it 7 days).
- **relay.datum.day**: `iroh-relay`, with no limit, for those whose URL carries its token.
- **Caddy** in front of both, with Let's Encrypt. The relays listen on 127.0.0.1 alone.

**The records are all in one file on the `pkarr-data` volume**, at `/var/lib/iroh-dns`. Lose it, and each account's
record is gone until a device of theirs signs it again. `snapshot-job.sh`, built into the `Dockerfile`'s image, takes a
snapshot of it twice a day.

## Changing it

**A snapshot of the records first**, listed as `available`, then edit `cloud-init.yaml` or `tofu/`, plan and apply:

```bash
DATA=$(tofu state show -no-color scaleway_block_volume.data | sed -n 's|^ *id *= "fr-par-1/\(.*\)"|\1|p')
scw block snapshot create volume-id=$DATA name=pkarr-before-change --wait
scw block snapshot list volume-id=$DATA
tofu plan -out change.tfplan                       # read it, then: tofu apply change.tfplan
```

cloud-init runs only at an instance's first boot, so **a change to it replaces the instance**: a few minutes down, on the
same address and with the same volume. `prevent_destroy` keeps tofu from destroying the volume, and Scaleway detaches a
Block Storage volume from an instance it terminates, never deletes it. The plan may replace
`scaleway_instance_server.relay` and nothing else that lasts. A rebuild asks Let's Encrypt for new certificates, at most
five a week for each name.

Then, on each new instance (SSH is open to `ssh_from` alone):

```bash
sudo cloud-init status --long                      # done, no errors
systemctl is-active iroh-dns-server iroh-relay caddy nftables
findmnt /var/lib/iroh-dns                          # a volume of its own, never the root disk
sudo passwd ops                                    # `ops` has no password yet, and sudo asks for none
echo 'ops ALL=(ALL) ALL' | sudo tee /etc/sudoers.d/90-cloud-init-users && sudo visudo -c
sudo -kn true                                      # refused: «a password is required»
```

- **The token**: `tofu output -raw relay_url` is what `datum sync relay` takes, on each copy. An invite carries it.
  A new one: `tofu apply -replace=random_password.relay_token`, which rebuilds the instance too.
- **The snapshot job's image**, after a change to `snapshot-job.sh` or the `Dockerfile`, with `I` a tag not used yet
  (`I=rg.fr-par.scw.cloud/pkarr-relay/pkarr-snapshot:<tag>`): `docker build --platform linux/amd64 -t $I .. && docker push $I`,
  then the `sha256:…` the push prints as `image_digest` in `terraform.tfvars`, and `tofu apply`. `scw jobs run list`
  shows its next run as `succeeded`. From nothing, the registry comes first:
  `tofu apply -target=scaleway_registry_namespace.relay -var image_digest=sha256:$(printf %064d 0)`.
- **State** holds the token, so it is never committed, nor is `terraform.tfvars`. The instance's user_data holds it too,
  for whoever may read the project's instances.
- **No QUIC address discovery**: it needs the certificate Caddy holds. Two native copies behind different routers may
  so stay on the relay, where n0's would help them find a direct way.

## Moving the box that was clicked together

Once. Its records are most likely on its boot disk, which goes with an instance that is replaced: so it is never
imported. It is turned off and kept until the new one is proven, and the records are copied to a volume of their own.

Set up, on the machine that holds the state (`scw`, `tofu`, `jq`):

```bash
cd infra/pkarr-relay/tofu
cp <the old tofu directory>/terraform.tfstate .    # the snapshot job's, whose resources keep their names here
cat > terraform.tfvars <<'E'
project_id         = "…"
organization_id    = "…"
ssh_key            = "ssh-ed25519 …"
ssh_from           = ["…"]
cloudflare_zone_id = "…"
image_digest       = "sha256:…"    # of the tag the job runs now: `image_uri` and the tag list, below
E
export CLOUDFLARE_API_TOKEN=…                      # one that may edit datum.day's DNS
tofu init
tofu state show scaleway_job_definition.snapshots | grep image_uri
scw registry tag list image-id=$(scw registry image list name=pkarr-snapshot -o json | jq -r '.[0].id') -o json |
  jq -r '.[]|.name,.digest'
scw instance server list; scw instance ip list; scw block volume list
OLD=…  IP=…  BOOT=…                                # the ids of the old server, its address and its boot volume
```

**1. Where are the records?** On the box: `lsblk -f; findmnt /var/lib/iroh-dns`. No output from `findmnt` means the boot
disk; a line with `pkarr-data` means a volume of its own.

**2. Snapshot them**, and see it listed as `available`. `SRC` is that volume: `$BOOT`, or the separate one.

```bash
SRC=$BOOT
scw block snapshot create volume-id=$SRC name=pkarr-before-tofu --wait
scw block snapshot list volume-id=$SRC
```

And keep one known record, to ask for again in step 6: yours, on a machine where `datum sync login` signed you in.

```bash
NAME=$(datum sync account | jq -r .name)
curl -sf https://pkarr.datum.day/pkarr/$NAME | sha256sum    # not e3b0c442…, which is nothing at all
```

**3. Import what exists.** Each says «Import successful!».

```bash
tofu import scaleway_instance_ip.relay fr-par-1/$IP
curl -s -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" \
  "https://api.cloudflare.com/client/v4/zones/<zone id>/dns_records?name=pkarr.datum.day" | jq -r '.result[]|.type,.id'
tofu import 'cloudflare_dns_record.a["pkarr"]' <zone id>/<the A record's id>
tofu import 'cloudflare_dns_record.caa["pkarr"]' <zone id>/<the CAA record's id>
tofu import scaleway_block_volume.data fr-par-1/$SRC    # ONLY if step 1 found a separate volume
tofu plan
```

The plan must end «0 to destroy», and create no `scaleway_instance_ip`. If it wants to replace the volume, set
`data_volume_gb` to the volume's own size. Don't go on otherwise.

**4. Records on the boot disk: copy them to the volume.** (On a separate volume already: `DATA=$SRC`, stop the relay as
below, take the first sum, and `sudo umount /var/lib/iroh-dns`.) From here until step 6, sign-ins use n0's relay.

```bash
tofu apply -target=scaleway_block_volume.data      # 1 to add, 0 to destroy
DATA=$(tofu state show -no-color scaleway_block_volume.data | sed -n 's|^ *id *= "fr-par-1/\(.*\)"|\1|p')
scw instance server attach-volume server-id=$OLD volume-id=$DATA
echo V=/dev/disk/by-id/scsi-0SCW_sbs_volume-$DATA   # the new disk's name on the box, by its id
```

On the box, first the `V=…` line just printed, then:

```bash
lsblk -f $V                                        # one disk, with no FSTYPE and no partitions
sudo systemctl disable --now iroh-dns-server
# Formats and copies only if that disk is there and its first MiB is all zeros.
sudo test -b "$V" && sudo cmp -n 1048576 "$V" /dev/zero && sudo mkfs.ext4 -L pkarr-data "$V" &&
  sudo mount "$V" /mnt && sudo cp -a /var/lib/iroh-dns/. /mnt/ && echo COPIED
sudo sh -c 'set -e; for d in /var/lib/iroh-dns /mnt; do cd $d; echo "$(find . -type f -exec sha256sum {} + | sort | sha256sum) $(find . -type f | wc -l) files in $d"; done'
sudo umount /mnt
```

It must say `COPIED`, and **the two last lines must have the same sum and the same count**, of one file or more. Keep them
for the pull request.

**5. Turn the old box off**, and take from it what the new one needs. Its boot disk stays as it was.

```bash
scw instance server stop $OLD --wait
scw instance server detach-volume volume-id=$DATA
scw instance ip detach $IP
```

**6. The new box.** The plan: «0 to destroy», `scaleway_instance_server.relay` created.

```bash
tofu plan -out new.tfplan && tofu apply new.tfplan
curl -s https://pkarr.datum.day/healthz            # {"status":"ok","version":"1.5.0",…}, after some minutes
curl -s https://relay.datum.day/healthz            # {"status":"ok","version":"1.3.0",…}
curl -sf https://pkarr.datum.day/pkarr/$NAME | sha256sum    # step 2's sum
curl -vI https://relay.datum.day 2>&1 | grep -i 'issuer\|expire'    # Let's Encrypt
ssh-keygen -R pkarr.datum.day                      # a new box, a new host key
```

On it, the checks under «Changing it», and that the records came along: `sudo ls -l /var/lib/iroh-dns` shows the file of
step 4, at its size or more. Then sign in to datum.day on a device that isn't: it finds its chains.

**7. Use the relay**, on each copy: `datum sync relay "$(tofu output -raw relay_url)"`; in datum.day, the Sync pane's
settings, «iroh relay». Then `datum sync`.

**8. After a week**, and once `scw block snapshot list volume-id=$DATA` shows the job's snapshots of the new volume, delete
the old server and its boot volume in the console. Its snapshots stay until you delete them.

**To go back**, before step 8: `scw instance server stop` the new one, `scw instance ip detach $IP`,
`scw instance ip attach $IP server-id=$OLD`, `scw instance server start $OLD`, and on it
`sudo systemctl enable --now iroh-dns-server`. Its records are as of step 4: **one signed on
the new box since is lost here** until its account signs again, though n0's relay keeps it for 7 days.
