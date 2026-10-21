use tonic::Request;

pub mod taxi_proto {
    tonic::include_proto!("taxi");
}
use taxi_proto::{taxi_service_client::TaxiServiceClient, ListRidersRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let channel = tonic::transport::Channel::from_static("http://127.0.0.1:50051")
        .connect()
        .await?;
    let mut client = TaxiServiceClient::new(channel)
        .max_decoding_message_size(64 * 1024 * 1024)
        .max_encoding_message_size(64 * 1024 * 1024);
    let request = Request::new(ListRidersRequest {});
    let response = client.list_riders(request).await?;
    println!("Riders: {:#?}", response.into_inner().vehicles);
    Ok(())
}
