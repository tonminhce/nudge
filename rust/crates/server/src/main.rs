#[tokio::main]
async fn main() -> anyhow::Result<()> {
    nudge_server::run_api().await
}
