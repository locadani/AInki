locals {
  github_repository_id = "1044396275"
}

module "app" {
  source = "../modules/cloud-run-app"

  project_id           = var.project_id
  region               = var.region
  name                 = "ainki"
  github_repository    = "locadani/AInki"
  github_repository_id = local.github_repository_id

  # The image sets the rest (port, web app folder, prices file, secure cookies).
  # AI_SPEECH_MODEL stays unset: voice is paused.
  env = {
    RUST_LOG      = "info"
    AI_TEXT_MODEL = var.ai_text_model
  }

  secret_env = {
    OPENAI_API_KEY = "openai-api-key"
  }

  # Attach a secret only once it has a version (infra/README.md).
  attach_database_url = true
  attached_secrets    = ["OPENAI_API_KEY"]

  depends_on = [google_project_service.apis]
}
