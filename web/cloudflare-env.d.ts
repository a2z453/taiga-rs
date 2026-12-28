declare namespace Cloudflare {
  interface Env {
    AUTH_USER_HEADER?: string;
    DB?: D1Database;
    BUCKET?: R2Bucket;
  }
}
