//! 공유 Herdr Space에 붙는 client 중계 준비(TS `prepareHerdrTaskClient`).
//! 원격 서버 소켓은 daemon이 이어 주면 그것을 쓰고, daemon이 없으면 ssh `-L` 터널로 로컬에 잇는다.
//! 어느 쪽이든 Herdr client는 로컬에서 띄워, 로컬 Herdr에 저장된 machine 목록을 client 화면에서 볼 수 있게 한다.

use std::sync::{Arc, Mutex};

use kanvibe_ai::codex_app_server::ForwardedUnixSocket;

use super::{
    HerdrClientRelay, HerdrTabBarPosition, RemoteHostSocketForward, TerminalRegistryDependencies,
};

pub(super) struct HerdrTaskClient {
    pub relay: Arc<dyn HerdrClientRelay>,
    pub workspace_id: String,
    pub client_socket_path: String,
    pub tab_bar_position: Option<HerdrTabBarPosition>,
    pub ssh_host: Option<String>,
    host_forward: Option<Arc<dyn RemoteHostSocketForward>>,
}

impl HerdrTaskClient {
    /// 중계와 원격 서버 소켓 포워딩을 차례로 정리한다
    pub fn close(&self) -> Result<(), String> {
        self.relay.close()?;
        close_host_forward(self.host_forward.as_ref())
    }
}

fn close_host_forward(
    host_forward: Option<&Arc<dyn RemoteHostSocketForward>>,
) -> Result<(), String> {
    match host_forward {
        Some(host_forward) => host_forward.close(),
        None => Ok(()),
    }
}

/// daemon이 없는 호스트의 Herdr 서버 소켓 ssh 터널. 닫으면 터널을 버려 ssh를 끝내고 임시 디렉터리를 지운다
struct SshTunnelSocketForward {
    socket_path: String,
    tunnel: Mutex<Option<Box<dyn ForwardedUnixSocket>>>,
}

impl RemoteHostSocketForward for SshTunnelSocketForward {
    fn socket_path(&self) -> String {
        self.socket_path.clone()
    }

    fn close(&self) -> Result<(), String> {
        let tunnel = self
            .tunnel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        drop(tunnel);
        Ok(())
    }
}

/// 원격 서버 소켓에 닿는 길. daemon·ssh 포워딩이거나, 로컬 서버면 서버 소켓 그대로다
struct UpstreamRoute {
    host_forward: Option<Arc<dyn RemoteHostSocketForward>>,
    upstream_socket_path: String,
}

impl UpstreamRoute {
    /// 중계를 만들지 못했을 때 열어 둔 포워딩을 정리한다. 원래 실패를 돌려주려고 정리 실패는 버린다
    fn close(&self) {
        let _ = close_host_forward(self.host_forward.as_ref());
    }
}

pub(super) fn prepare_herdr_task_client(
    dependencies: &TerminalRegistryDependencies,
    session_name: &str,
    workspace_id: Option<String>,
    ssh_host: Option<&str>,
) -> Result<HerdrTaskClient, String> {
    let workspace_id =
        workspace_id.ok_or_else(|| "공유 Herdr Space를 찾을 수 없습니다.".to_string())?;
    let tab_bar_position = dependencies.herdr.client_tab_bar_position(ssh_host);
    let server_socket_path = dependencies
        .herdr
        .client_socket_path(session_name, ssh_host)
        .map_err(|error| error.to_string())?;
    let route = open_upstream_route(dependencies, ssh_host, &server_socket_path)?;
    let relay = dependencies
        .herdr_relays
        .create(&route.upstream_socket_path, &workspace_id)
        .inspect_err(|_| route.close())?;
    Ok(HerdrTaskClient {
        client_socket_path: relay.socket_path(),
        relay,
        workspace_id,
        tab_bar_position,
        ssh_host: ssh_host.map(str::to_string),
        host_forward: route.host_forward,
    })
}

fn open_upstream_route(
    dependencies: &TerminalRegistryDependencies,
    ssh_host: Option<&str>,
    server_socket_path: &str,
) -> Result<UpstreamRoute, String> {
    let Some(ssh_host) = ssh_host else {
        return Ok(UpstreamRoute {
            host_forward: None,
            upstream_socket_path: server_socket_path.to_string(),
        });
    };
    let host_forward = match dependencies.remote_hosts.connection(ssh_host)? {
        Some(connection) => connection.forward_socket(server_socket_path)?,
        None => forward_server_socket_over_ssh(dependencies, ssh_host, server_socket_path)?,
    };
    Ok(UpstreamRoute {
        upstream_socket_path: host_forward.socket_path(),
        host_forward: Some(host_forward),
    })
}

/// daemon 없이 원격 Herdr 서버 소켓만 ssh `-L` 터널로 로컬 임시 소켓에 잇는다
fn forward_server_socket_over_ssh(
    dependencies: &TerminalRegistryDependencies,
    ssh_host: &str,
    server_socket_path: &str,
) -> Result<Arc<dyn RemoteHostSocketForward>, String> {
    let tunnel = dependencies
        .socket_forwarder
        .forward(ssh_host, server_socket_path)
        .map_err(|error| {
            format!("{ssh_host}의 Herdr 서버 소켓을 로컬로 잇지 못했습니다: {error}")
        })?;
    Ok(Arc::new(SshTunnelSocketForward {
        socket_path: tunnel.local_path().to_string(),
        tunnel: Mutex::new(Some(tunnel)),
    }))
}
