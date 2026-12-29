# Deployment

Pick the guide that matches where you want voicegate to run:

- [local.md](local.md): one machine with Docker, CPU only. One command starts
  the full stack. Start here.
- [kubernetes.md](kubernetes.md): any Kubernetes cluster, with the manifests in
  `deploy/k8s`.
- [clouds.md](clouds.md): what works today on AWS, Azure and GCP, and what is
  planned.

Image build options (build args, the optional Whisper and GPU image) are in
[local.md](local.md#image-reference).
