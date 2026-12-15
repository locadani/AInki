variable "project_id" {
  description = "Google Cloud project ID (kept out of the repository; see terraform.tfvars.example)."
  type        = string
}

variable "state_bucket" {
  description = "Bucket that holds Terraform state, created by infra/bootstrap."
  type        = string
}

variable "region" {
  description = "Region for every regional resource."
  type        = string
  default     = "europe-west3"
}

variable "ai_text_model" {
  description = "The OpenAI model that writes cards. It needs a price in config/prices.toml, which ships in the image."
  type        = string
  default     = "gpt-6.1-terra"
}
