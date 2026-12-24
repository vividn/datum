# The host of pkarr.datum.day and relay.datum.day: its address, the records' volume, its firewall, the instance, DNS.
# ../README.md has how the box that was clicked together moves here, and how to change this.

variable "ssh_key" {
  type        = string
  description = "The public SSH key of the box's one user, ops"
}
variable "ssh_from" {
  type        = list(string)
  description = "The addresses SSH is open to"
}
variable "cloudflare_zone_id" { type = string }
variable "data_volume_gb" {
  type        = number
  default     = 10
  description = "An imported volume's own size: a smaller one here would replace it, which prevent_destroy refuses"
}

resource "scaleway_instance_ip" "relay" {
  lifecycle { prevent_destroy = true }
}

# Every account's sign-in record.
resource "scaleway_block_volume" "data" {
  name       = "pkarr-data"
  size_in_gb = var.data_volume_gb
  iops       = 5000
  lifecycle { prevent_destroy = true }
}

resource "scaleway_instance_security_group" "relay" {
  name                   = "pkarr-relay"
  inbound_default_policy = "drop"

  dynamic "inbound_rule" {
    for_each = var.ssh_from
    content {
      action   = "accept"
      port     = 22
      ip_range = "${inbound_rule.value}/${strcontains(inbound_rule.value, ":") ? 128 : 32}"
    }
  }
  inbound_rule {
    action = "accept"
    port   = 80
  }
  inbound_rule {
    action = "accept"
    port   = 443
  }
  inbound_rule { # HTTP/3
    action   = "accept"
    protocol = "UDP"
    port     = 443
  }
  inbound_rule {
    action   = "accept"
    protocol = "ICMP"
  }
}

resource "random_password" "relay_token" {
  length  = 43
  special = false # it rides in a URL
}
resource "scaleway_secret" "relay_token" {
  name = "iroh-relay-token"
}
resource "scaleway_secret_version" "relay_token" {
  secret_id = scaleway_secret.relay_token.id
  data      = random_password.relay_token.result
}

# cloud-init runs at an instance's first boot alone, and the provider changes user_data in place: so a change of it
# replaces the instance, which keeps its address and the records' volume.
resource "terraform_data" "cloud_init" {
  input = templatefile("${path.module}/../cloud-init.yaml", {
    ssh_key     = var.ssh_key
    ssh_from    = var.ssh_from
    relay_token = scaleway_secret_version.relay_token.data
  })
}

resource "scaleway_instance_server" "relay" {
  name                  = "pkarr-relay"
  type                  = "DEV1-S"
  image                 = "debian_trixie"
  ip_id                 = scaleway_instance_ip.relay.id
  security_group_id     = scaleway_instance_security_group.relay.id
  additional_volume_ids = [scaleway_block_volume.data.id]
  user_data             = { cloud-init = terraform_data.cloud_init.input }

  root_volume {
    volume_type = "sbs_volume"
    size_in_gb  = 10
  }
  lifecycle { replace_triggered_by = [terraform_data.cloud_init] }
}

resource "cloudflare_dns_record" "a" {
  for_each = toset(["pkarr", "relay"])
  zone_id  = var.cloudflare_zone_id
  name     = "${each.key}.datum.day"
  type     = "A"
  content  = scaleway_instance_ip.relay.address
  ttl      = 300
  proxied  = false # Let's Encrypt's challenge must reach Caddy
}
resource "cloudflare_dns_record" "caa" {
  for_each = toset(["pkarr", "relay"])
  zone_id  = var.cloudflare_zone_id
  name     = "${each.key}.datum.day"
  type     = "CAA"
  ttl      = 300
  data     = { flags = 0, tag = "issue", value = "letsencrypt.org" }
}

# What `datum sync relay` takes.
output "relay_url" {
  value     = "https://relay.datum.day/?token=${random_password.relay_token.result}"
  sensitive = true
}
