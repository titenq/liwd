//! Local RDCleanPath proxy between the IronRDP web client and GNOME Remote Desktop.
//!
//! The WebView cannot open raw TCP sockets, so the IronRDP client speaks
//! RDCleanPath over a WebSocket. This proxy listens on loopback only, accepts
//! a single destination (the LiWD desktop inside WSL), performs the
//! X.224 negotiation and the TLS handshake with the RDP server, returns the
//! server certificate chain to the client, and then relays bytes both ways.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use ironrdp_rdcleanpath::{RDCleanPathMessage, RDCleanPathPdu};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::Message;

pub const RDP_DESTINATION: &str = "127.0.0.1:3389";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

#[allow(dead_code)]
pub struct RdpProxy {
    pub address: SocketAddr,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

#[allow(dead_code)]
impl RdpProxy {
    /// Starts the proxy on an ephemeral loopback port.
    ///
    /// `token` is the one-time credential the web client must present as its
    /// RDCleanPath `proxy_auth` value. It keeps other local processes from
    /// using the proxy while the desktop is running.
    pub async fn start(token: String) -> Result<Self, String> {
        Self::start_with_destination(token, RDP_DESTINATION.to_string()).await
    }

    pub async fn start_with_destination(
        token: String,
        destination: String,
    ) -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|error| format!("Could not start the RDP proxy: {error}"))?;
        let address = listener
            .local_addr()
            .map_err(|error| format!("Could not read the RDP proxy address: {error}"))?;
        let (shutdown, mut shutdown_rx) = oneshot::channel::<()>();

        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, _peer)) => {
                                let token = token.clone();
                                let destination = destination.clone();
                                tokio::spawn(async move {
                                    let _ = handle_client(stream, &token, &destination).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        Ok(Self {
            address,
            shutdown: Some(shutdown),
            task: Some(task),
        })
    }

    pub fn proxy_url(&self) -> String {
        format!("ws://{}", self.address)
    }

    /// Synchronous shutdown for the window-close handler, which cannot await.
    pub fn abort(mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }

    pub async fn stop(mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

fn validate_request(
    destination: &str,
    expected_destination: &str,
    proxy_auth: &str,
    expected_token: &str,
) -> Result<(), String> {
    if destination != expected_destination {
        return Err(format!("Unexpected RDP destination: {destination}"));
    }
    if proxy_auth != expected_token {
        return Err("Invalid RDP proxy token.".to_string());
    }
    Ok(())
}

fn tpkt_length(header: &[u8]) -> Result<usize, String> {
    if header.len() < 4 || header[0] != 3 {
        return Err("Invalid X.224 response from the RDP server.".to_string());
    }
    let length = usize::from(u16::from_be_bytes([header[2], header[3]]));
    if length < 4 {
        return Err("Invalid X.224 response length from the RDP server.".to_string());
    }
    Ok(length)
}

/// Accepts the GNOME Remote Desktop certificate (self-signed, generated inside
/// the LiWD distribution) and records the chain so it can be returned to the
/// IronRDP client in the RDCleanPath response. The connection stays on the WSL virtual network, and the desktop
/// password still authenticates the session.
#[derive(Debug)]
struct CaptureCertVerifier {
    chain: Arc<Mutex<Vec<Vec<u8>>>>,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for CaptureCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let mut chain = vec![end_entity.as_ref().to_vec()];
        chain.extend(intermediates.iter().map(|cert| cert.as_ref().to_vec()));
        if let Ok(mut captured) = self.chain.lock() {
            *captured = chain;
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

async fn handle_client(
    stream: TcpStream,
    expected_token: &str,
    expected_destination: &str,
) -> Result<(), String> {
    let websocket = tokio::time::timeout(HANDSHAKE_TIMEOUT, tokio_tungstenite::accept_async(stream))
        .await
        .map_err(|_| "Timed out waiting for the RDP client.".to_string())?
        .map_err(|error| format!("Could not accept the RDP client: {error}"))?;
    let (mut ws_write, mut ws_read) = websocket.split();

    let request_bytes = loop {
        let message = tokio::time::timeout(HANDSHAKE_TIMEOUT, ws_read.next())
            .await
            .map_err(|_| "Timed out waiting for the RDCleanPath request.".to_string())?
            .ok_or_else(|| "The RDP client disconnected before the RDCleanPath request.".to_string())?
            .map_err(|error| format!("Could not read the RDCleanPath request: {error}"))?;
        match message {
            Message::Binary(bytes) => break bytes.to_vec(),
            Message::Ping(payload) => {
                let _ = ws_write.send(Message::Pong(payload)).await;
            }
            Message::Close(_) => return Ok(()),
            _ => {}
        }
    };

    let message = RDCleanPathPdu::from_der(&request_bytes)
        .map_err(|error| format!("Invalid RDCleanPath request: {error}"))?
        .into_message()
        .map_err(|error| format!("Incomplete RDCleanPath request: {error}"))?;

    let (destination, proxy_auth, preconnection_blob, x224_request) = match message {
        RDCleanPathMessage::Request {
            destination,
            proxy_auth,
            preconnection_blob,
            x224_connection_request,
            ..
        } => (
            destination,
            proxy_auth,
            preconnection_blob,
            x224_connection_request.as_bytes().to_vec(),
        ),
        _ => return Err("Expected an RDCleanPath connection request.".to_string()),
    };

    if let Err(error) = validate_request(&destination, expected_destination, &proxy_auth, expected_token) {
        let response = RDCleanPathPdu::new_http_error(401)
            .to_der()
            .map_err(|der_error| format!("Could not encode the RDCleanPath error: {der_error}"))?;
        let _ = ws_write.send(Message::Binary(response.into())).await;
        return Err(error);
    }

    let mut server = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(expected_destination))
        .await
        .map_err(|_| "Timed out connecting to the LiWD desktop.".to_string())?
        .map_err(|error| format!("Could not connect to the LiWD desktop: {error}"))?;

    if let Some(blob) = preconnection_blob.filter(|blob| !blob.is_empty()) {
        server
            .write_all(blob.as_bytes())
            .await
            .map_err(|error| format!("Could not send the preconnection blob: {error}"))?;
    }
    server
        .write_all(&x224_request)
        .await
        .map_err(|error| format!("Could not send the X.224 request: {error}"))?;

    let mut header = [0_u8; 4];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, server.read_exact(&mut header))
        .await
        .map_err(|_| "Timed out waiting for the X.224 response.".to_string())?
        .map_err(|error| format!("Could not read the X.224 response: {error}"))?;
    let total_length = tpkt_length(&header)?;
    let mut x224_response = header.to_vec();
    x224_response.resize(total_length, 0);
    tokio::time::timeout(
        HANDSHAKE_TIMEOUT,
        server.read_exact(&mut x224_response[4..]),
    )
    .await
    .map_err(|_| "Timed out reading the X.224 response.".to_string())?
    .map_err(|error| format!("Could not read the X.224 response: {error}"))?;

    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let captured_chain = Arc::new(Mutex::new(Vec::new()));
    let verifier = Arc::new(CaptureCertVerifier {
        chain: Arc::clone(&captured_chain),
        algorithms: rustls::crypto::aws_lc_rs::default_provider().signature_verification_algorithms,
    });
    let config = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(config));
    let server_host = expected_destination.rsplit_once(':').map(|(host, _)| host).unwrap_or(expected_destination);
    let server_name = ServerName::try_from(server_host.to_string())
        .map_err(|error| format!("Invalid RDP server name: {error}"))?;
    let tls_stream = tokio::time::timeout(HANDSHAKE_TIMEOUT, connector.connect(server_name, server))
        .await
        .map_err(|_| "Timed out on the TLS handshake with the LiWD desktop.".to_string())?
        .map_err(|error| format!("TLS handshake with the LiWD desktop failed: {error}"))?;

    let chain = captured_chain
        .lock()
        .map(|chain| chain.clone())
        .unwrap_or_default();
    let response = RDCleanPathPdu::new_response(expected_destination.to_string(), x224_response, chain)
        .map_err(|error| format!("Could not build the RDCleanPath response: {error}"))?
        .to_der()
        .map_err(|error| format!("Could not encode the RDCleanPath response: {error}"))?;
    ws_write
        .send(Message::Binary(response.into()))
        .await
        .map_err(|error| format!("Could not send the RDCleanPath response: {error}"))?;

    relay(ws_write, ws_read, tls_stream).await
}

async fn relay(
    mut ws_write: futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<TcpStream>,
        Message,
    >,
    mut ws_read: futures_util::stream::SplitStream<tokio_tungstenite::WebSocketStream<TcpStream>>,
    tls_stream: tokio_rustls::client::TlsStream<TcpStream>,
) -> Result<(), String> {
    let (mut tls_read, mut tls_write) = tokio::io::split(tls_stream);
    let mut buffer = vec![0_u8; 64 * 1024];

    loop {
        tokio::select! {
            message = ws_read.next() => {
                match message {
                    Some(Ok(Message::Binary(bytes))) => {
                        tls_write
                            .write_all(&bytes)
                            .await
                            .map_err(|error| format!("Could not forward data to the desktop: {error}"))?;
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = ws_write.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
            read = tls_read.read(&mut buffer) => {
                match read {
                    Ok(0) => break,
                    Ok(count) => {
                        ws_write
                            .send(Message::Binary(buffer[..count].to_vec().into()))
                            .await
                            .map_err(|error| format!("Could not forward data to the RDP client: {error}"))?;
                    }
                    Err(_) => break,
                }
            }
        }
    }

    let _ = tls_write.shutdown().await;
    let _ = ws_write.close().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_liwd_destination_and_token() {
        assert!(validate_request(RDP_DESTINATION, RDP_DESTINATION, "secret", "secret").is_ok());
        assert!(validate_request("172.18.115.4:3389", "172.18.115.4:3389", "secret", "secret").is_ok());
        assert!(validate_request("192.168.0.10:3389", RDP_DESTINATION, "secret", "secret").is_err());
        assert!(validate_request(RDP_DESTINATION, RDP_DESTINATION, "wrong", "secret").is_err());
    }

    #[test]
    fn reads_tpkt_length() {
        assert_eq!(tpkt_length(&[3, 0, 0, 19]).unwrap(), 19);
        assert!(tpkt_length(&[2, 0, 0, 19]).is_err());
        assert!(tpkt_length(&[3, 0, 0, 3]).is_err());
    }
}
