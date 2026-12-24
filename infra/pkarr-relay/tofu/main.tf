# The project's providers and variables, and the relay's snapshot job. The relay's own host is in relay.tf.
#
# The job's API key goes straight into Secret Manager (`secret_id` below) and never into the state file. Credentials
# for tofu itself come from your environment (SCW_ACCESS_KEY and SCW_SECRET_KEY, or ~/.config/scw;
# CLOUDFLARE_API_TOKEN, one that may edit datum.day's DNS).

terraform {
  required_providers {
    scaleway   = { source = "scaleway/scaleway", version = "~> 2.96" }
    cloudflare = { source = "cloudflare/cloudflare", version = "~> 5.30" }
    random     = { source = "hashicorp/random", version = "~> 3.9" }
  }
}

variable "project_id" { type = string }
variable "organization_id" { type = string }
variable "image_digest" {
  type        = string
  description = "The snapshot job's image, as sha256:…: a tag could be moved to other code, which would run with the job's key"
  validation {
    condition     = can(regex("^sha256:[0-9a-f]{64}$", var.image_digest))
    error_message = "A digest, sha256: and 64 hex digits, not a tag."
  }
}

provider "scaleway" {
  project_id      = var.project_id
  organization_id = var.organization_id
  region          = "fr-par"
  zone            = "fr-par-1"
}

resource "scaleway_registry_namespace" "relay" {
  name      = "pkarr-relay"
  is_public = false
}

# Who the job is: an application that may touch block storage in this project and nothing else.
resource "scaleway_iam_application" "snapshots" {
  name = "pkarr-snapshots"
}

resource "scaleway_iam_policy" "snapshots" {
  name           = "pkarr-snapshots"
  application_id = scaleway_iam_application.snapshots.id
  rule {
    project_ids          = [var.project_id]
    permission_set_names = ["BlockStorageFullAccess"]
  }
}

resource "scaleway_secret" "snapshots_key" {
  name = "pkarr-snapshots-api-key"
}

resource "scaleway_iam_api_key" "snapshots" {
  application_id     = scaleway_iam_application.snapshots.id
  default_project_id = var.project_id
  secret_id          = scaleway_secret.snapshots_key.id
  description        = "pkarr relay snapshot job"
}

resource "scaleway_job_definition" "snapshots" {
  name                   = "pkarr-snapshots"
  image_uri              = "${scaleway_registry_namespace.relay.endpoint}/pkarr-snapshot@${var.image_digest}"
  cpu_limit              = 140
  memory_limit           = 256
  local_storage_capacity = 1000 # MiB; the image and scw's scratch need little
  timeout                = "10m"

  # Twice a day, a Hanoi rotation (../snapshot-job.sh); UTC, an hour before the relay's 04:30 reboot.
  cron {
    schedule = "30 3,15 * * *"
    timezone = "UTC"
  }

  env = {
    VOLUME_ID                   = split("/", scaleway_block_volume.data.id)[1] # without its zone
    ZONE                        = "fr-par-1"
    SCW_ACCESS_KEY              = scaleway_iam_api_key.snapshots.access_key
    SCW_DEFAULT_PROJECT_ID      = var.project_id
    SCW_DEFAULT_ORGANIZATION_ID = var.organization_id
  }

  secret_reference {
    secret_id   = scaleway_secret.snapshots_key.id
    environment = "SCW_SECRET_KEY"
  }
}

output "image" {
  value = scaleway_job_definition.snapshots.image_uri
}
