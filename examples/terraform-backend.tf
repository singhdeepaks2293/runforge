# Example: use RunForge as the Terraform HTTP state backend.
# RunForge stores state + locking in its data envelope (Implemented+tested).
#
# 1. In RunForge, create a Terraform backend/state (UI or API) and copy the
#    state URL + token it gives you.
# 2. Put the token in an environment variable / CI secret, never in git:
#      export TF_HTTP_PASSWORD="<runforge-token>"
# 3. terraform init   (migrates existing state if you confirm)
#
# Field names follow Terraform's built-in "http" backend. Verify the exact
# URL shape against your RunForge build's /api/openapi.json.
terraform {
  required_version = ">= 1.5"
  backend "http" {
    # Replace with the URL RunForge issued for this state, e.g.:
    address        = "http://localhost:8080/api/terraform/state/example"
    lock_address   = "http://localhost:8080/api/terraform/state/example/lock"
    unlock_address = "http://localhost:8080/api/terraform/state/example/lock"
    lock_method    = "POST"
    unlock_method  = "DELETE"
    username       = "runforge" # token via TF_HTTP_PASSWORD env var
    # password     = ""         # DO NOT hardcode; use TF_HTTP_PASSWORD
  }
}

# Trivial resource so `terraform plan` works with no cloud account.
resource "terraform_data" "example" {
  input = "hello from RunForge terraform backend example"
}

output "example" {
  value = terraform_data.example.output
}
