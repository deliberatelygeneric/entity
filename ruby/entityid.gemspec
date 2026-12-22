# frozen_string_literal: true

require_relative "lib/entityid/version"

Gem::Specification.new do |spec|
  spec.name = "entityid"
  spec.version = EntityId::VERSION
  spec.authors = ["Deliberately Generic"]
  spec.summary = "A pragmatic, friendly and efficient unique identifier"
  spec.description = "Prefixed, sortable, 63-bit unique IDs such as user_0JEZkG9znAe, and secret IDs for API keys."
  spec.homepage = "https://github.com/deliberatelygeneric/entity"
  spec.license = "Apache-2.0"
  spec.required_ruby_version = ">= 3.3"
  spec.metadata = {
    "source_code_uri" => "https://github.com/deliberatelygeneric/entity/tree/main/ruby",
    "changelog_uri" => "https://github.com/deliberatelygeneric/entity/blob/main/CHANGELOG.md",
    "bug_tracker_uri" => "https://github.com/deliberatelygeneric/entity/issues",
    "rubygems_mfa_required" => "true"
  }
  spec.files = Dir.chdir(__dir__) { Dir["lib/**/*.rb", "sig/**/*.rbs", "README.md", "LICENSE"] }
end
