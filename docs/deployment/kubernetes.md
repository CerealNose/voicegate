# Deploy voicegate on Kubernetes

The manifests in [`deploy/k8s/`](../../deploy/k8s/) run voicegate on any
Kubernetes 1.28 or later cluster, including EKS, AKS and GKE. They are plain
YAML with a `kustomization.yaml`, so `kubectl apply -k` is all you need. There
is no Helm chart.

For cloud-specific notes (object storage, keys, identity) see
[clouds.md](clouds.md). To try voicegate first on one machine, see
[local.md](local.md).

## What gets deployed

`kubectl apply -k deploy/k8s` creates, in the `voicegate` namespace:

| File | Objects |
|------|---------|
| `namespace.yaml` | the `voicegate` namespace |
| `configmap.yaml` | `voicegate-config`: non-secret settings |
| `redis.yaml` | Redis Deployment, Service and a 5 GiB PVC (job queue) |
| `control-deployment.yaml` | control plane: 1 replica (SQLite and DuckDB on a 10 GiB PVC), internal Service on 8081 |
| `api-deployment.yaml` | API: 2 replicas, Service on port 80 |
| `worker-deployment.yaml` | CPU workers with tinyasr: 2 replicas, an initContainer that fetches models, and a HorizontalPodAutoscaler (2 to 20 pods at 70% CPU) |

Not applied by default, for you to adapt:

- `secret.example.yaml`: the shape of the `voicegate-secrets` Secret.
- `ingress.example.yaml`: an Ingress for ingress-nginx with TLS.
- `worker-gpu.example.yaml`: a GPU worker using the Whisper engine.

Every voicegate pod runs as UID 10001 with no privilege escalation, all
capabilities dropped, a read-only root filesystem (writable `/tmp` and data
volumes only), the `RuntimeDefault` seccomp profile and no service account
token. Redis runs as its image's `redis` user (UID 999).

PVCs use the cluster's default StorageClass.

## Steps

### 1. Build and push the images to your own registry

Build the images from the repository root, then push them to a registry your
cluster can pull from and that your firm controls (ECR, ACR, Artifact Registry
or an internal one). This repository does not publish images.

```bash
REG=registry.example.internal/voicegate   # your registry
TAG=0.1.0

docker build -f docker/Dockerfile.api                     -t $REG/voicegate-api:$TAG .
docker build -f docker/Dockerfile.control --target runtime -t $REG/voicegate-control:$TAG .
docker build -f docker/Dockerfile.worker                  -t $REG/voicegate-worker:$TAG .
# then: docker push each image to your registry
```

Set the same names under `images:` in `deploy/k8s/kustomization.yaml`, or in an
overlay of your own:

```bash
cd deploy/k8s
kustomize edit set image \
  voicegate-api=$REG/voicegate-api:$TAG \
  voicegate-control=$REG/voicegate-control:$TAG \
  voicegate-worker=$REG/voicegate-worker:$TAG
```

### 2. Create the namespace and Secret

```bash
kubectl apply -f deploy/k8s/namespace.yaml

kubectl -n voicegate create secret generic voicegate-secrets \
  --from-literal=VOICEGATE_INTERNAL_SECRET="$(openssl rand -hex 32)" \
  --from-literal=AWS_ACCESS_KEY_ID=... \
  --from-literal=AWS_SECRET_ACCESS_KEY=...
```

Leave out the `AWS_*` keys when the pods get object storage access from a
workload identity instead (see [clouds.md](clouds.md)).

### 3. Point it at your bucket

Edit `deploy/k8s/configmap.yaml`: `VOICEGATE_S3_BUCKET`, `VOICEGATE_S3_REGION`
and `AWS_REGION`. For an S3-compatible store that is not AWS S3, also set
`AWS_ENDPOINT_URL_S3` (and `VOICEGATE_S3_ENDPOINT` to the same value).

### 4. Apply

```bash
kubectl apply -k deploy/k8s
kubectl -n voicegate get pods -w
```

Check the API from inside the cluster:

```bash
kubectl -n voicegate port-forward svc/voicegate-api 8080:80
curl -s http://127.0.0.1:8080/health
```

To expose the API, adapt `ingress.example.yaml` to your ingress controller,
host name and TLS secret.

## tinyasr models

Each worker pod runs an initContainer, `fetch-models`, from the worker image.
It runs `scripts/fetch-models.sh` into an `emptyDir` at `/models/tinyasr` for
the languages in `VOICEGATE_TINYASR_LANGUAGES`, and checks each file's SHA-256.
The worker container then mounts that directory read-only. If the files are
missing, the worker exits at startup and the pod restarts.

The initContainer needs outbound HTTPS to Hugging Face. In a cluster without
egress:

1. Fetch the files once on a machine that has access:
   `scripts/fetch-models.sh ./tinyasr-models en`.
2. Put them on a volume the worker pods can read (a ReadOnlyMany PVC, or bake
   them into an image built on top of the worker image).
3. In your overlay, remove the `fetch-models` initContainer and replace the
   `models` `emptyDir` with that volume, mounted at `/models/tinyasr`.

## Sizing

The worker requests 1 CPU and 1 GiB of memory and is limited to 2 CPU and
2 GiB. Treat these as a starting point for tinyasr on CPU: run your own audio
through it, watch `kubectl top pods`, and adjust. Each worker pod handles one
job at a time, so throughput scales with the number of pods; the
HorizontalPodAutoscaler adds pods when CPU use passes 70% (it needs
metrics-server in the cluster).

The API requests 250m CPU and 256 MiB; the control plane 100m and 256 MiB.

## GPU workers (optional)

`worker-gpu.example.yaml` runs a worker with `VOICEGATE_ASR_ENGINE=whisper` on
a GPU node. It needs an image built with `--build-arg WORKER_FEATURES=whisper`
(see [local.md](local.md#optional-the-whisper-engine-and-gpu-image)), the
NVIDIA device plugin, and a Whisper model file that you put on the
`voicegate-whisper-models` volume yourself. The image limits described in
local.md apply here too.

## Known gaps

The code-level gaps listed in [local.md](local.md#known-gaps) apply to
Kubernetes as well. In particular, until the api and worker read
`VOICEGATE_REDIS_URL`, they will not find the `redis` Service. The control
plane holds its state on one ReadWriteOnce volume, so it cannot run more than
one replica.

## Remove

```bash
kubectl delete -k deploy/k8s
```

This deletes the PVCs and their data (queue and control plane database). Your
object storage bucket is not touched.
