# Homebrew Formula for wkhtmltopdf-rust (`wkrs`)
#
# Note: After the GitHub Release for v0.7.2 finishes publishing, populate each
# `sha256` line below from the published `SHA256SUMS.txt` asset (or grab the
# pre-populated `wkrs.rb` asset attached directly to the GitHub Release):
#   https://github.com/strugglerx/wkhtmltopdf-rust/releases/download/v0.7.2/SHA256SUMS.txt

class Wkrs < Formula
  desc "Pure-Rust HTML/CSS to vector PDF & PNG/JPEG rendering engine (zero headless browser)"
  homepage "https://github.com/strugglerx/wkhtmltopdf-rust"
  version "0.7.2"
  license :cannot_represent # MIT + NO CLAUDE License (LicenseRef-MITNC-1.0)

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/strugglerx/wkhtmltopdf-rust/releases/download/v#{version}/wkrs-v#{version}-macos-arm64.tar.gz"
      # sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    else
      url "https://github.com/strugglerx/wkhtmltopdf-rust/releases/download/v#{version}/wkrs-v#{version}-macos-amd64.tar.gz"
      # sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/strugglerx/wkhtmltopdf-rust/releases/download/v#{version}/wkrs-v#{version}-linux-arm64.tar.gz"
      # sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    else
      url "https://github.com/strugglerx/wkhtmltopdf-rust/releases/download/v#{version}/wkrs-v#{version}-linux-amd64.tar.gz"
      # sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    end
  end

  def install
    bin.install "wkrs"
    doc.install "README.md", "README_ZH.md", "LICENSE"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/wkrs --version")
    (testpath/"hello.html").write("<!DOCTYPE html><html><body><h1>Hello wkrs</h1></body></html>")
    system bin/"wkrs", testpath/"hello.html", testpath/"hello.pdf"
    assert_predicate testpath/"hello.pdf", :exist?
  end
end
