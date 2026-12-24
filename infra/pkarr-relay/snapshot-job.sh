#!/bin/sh
# The relay's snapshots, as a Scaleway Serverless Job twice a day (a sign-in suffers a lot if this data
# is lost). Scaleway has no snapshot schedule for Block Storage volumes. Runs in `alpine:3.22`: the official scaleway/cli image is FROM scratch.
#
# The rotation is datum's (`datum help backup`): slot 0 is the first snapshot, kept forever; each later one, at
# period p (12 h) since slot 0, goes to slot 1 + trailing_zeros(p), replacing what that slot held. A year is about
# twelve snapshots, from hours to months back. Only snapshots tagged pkarr-auto are touched; one made by hand never.
#
# Environment: VOLUME_ID, ZONE (e.g. fr-par-1), and the API key as SCW_ACCESS_KEY, SCW_SECRET_KEY (a secret),
# SCW_DEFAULT_PROJECT_ID, SCW_DEFAULT_ORGANIZATION_ID. SCW (default scw) and NOW (default the clock) exist for tests.
set -eu
PERIOD=43200
scw() { "${SCW:-scw}" "$@"; }
# `list` has no tag filter (scw 2.37); keep only this job's snapshots here, so one made by hand is never touched.
# Two steps, not a pipe: busybox sh has no pipefail, and a failed list read as empty would take a new slot 0 every run.
all=$(scw block snapshot list volume-id="$VOLUME_ID" zone="$ZONE" -o json)
mine=$(printf '%s' "$all" | jq '[.[] | select(.tags | index("pkarr-auto"))]')
take() { scw block snapshot create volume-id="$VOLUME_ID" name="pkarr-slot-$1-$(date -u +%Y%m%dT%H%M)" tags.0=pkarr-auto tags.1="slot-$1" zone="$ZONE" >/dev/null; echo "pkarr snapshot job: slot $1 taken"; }

t0=$(printf '%s' "$mine" | jq -r '[.[] | select(.tags | index("slot-0"))] | sort_by(.created_at) | .[0].created_at // empty')
if [ -z "$t0" ]; then take 0; exit 0; fi
s0=$(printf '%s' "$t0" | jq -Rr 'sub("\\.[0-9]+"; "") | sub("\\+00:00$"; "Z") | fromdateiso8601')
now=${NOW:-$(date -u +%s)}
p=$(( (now - s0 + PERIOD / 2) / PERIOD ))   # rounded: a job that starts a few minutes late keeps its period
if [ "$p" -lt 1 ]; then echo "pkarr snapshot job: still slot 0's period; nothing to do"; exit 0; fi
slot=1; n=$p
while [ $((n % 2)) -eq 0 ]; do slot=$((slot + 1)); n=$((n / 2)); done

old=$(printf '%s' "$mine" | jq -r --arg s "slot-$slot" '.[] | select(.tags | index($s)) | .id')
take "$slot"            # the new one first: a failure here leaves the old one standing
for id in $old; do scw block snapshot delete "$id" zone="$ZONE" >/dev/null; echo "pkarr snapshot job: replaced $id"; done
