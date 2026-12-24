# The relay's snapshot job as its own image. Everything
# the job runs is fixed at build time and readable here: no script pasted into a console, no package fetched per run.
# Versions pinned to Alpine 3.22's at the time of writing; bump them deliberately.
FROM alpine:3.22
RUN apk add --no-cache scaleway-cli=2.37.0-r8 jq=1.8.2-r0
COPY snapshot-job.sh /usr/local/bin/snapshot-job
RUN chmod 0755 /usr/local/bin/snapshot-job
USER nobody
ENV HOME=/tmp
ENTRYPOINT ["/usr/local/bin/snapshot-job"]
