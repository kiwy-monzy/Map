import os
import json
import subprocess
from datetime import datetime, timedelta

# Base URL for the API
BASE_URL = "http://localhost:8000"

# Headers required for the SGR API
HEADERS = {
    "Content-Type": "application/json",
    "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36",
    "CustomHeaderParam": "197.250.198.0",
    "Content-MD5": "c353ba9aa1ae612b6527bf8663016d8d"
}

def run_curl(method, endpoint, data=None):
    """Run a curl command and return the response"""
    curl_cmd = ["curl", "-X", method, "-s"]
    
    # Add headers
    for key, value in HEADERS.items():
        curl_cmd.extend(["-H", f"{key}: {value}"])
    
    # Add data for POST requests
    if data:
        curl_cmd.extend(["-d", json.dumps(data)])
    
    # Add URL
    url = f"{BASE_URL}{endpoint}"
    curl_cmd.append(url)
    
    print(f"\n=== Testing {method} {endpoint} ===")
    print("Command:", " ".join(curl_cmd))
    
    try:
        result = subprocess.run(curl_cmd, capture_output=True, text=True)
        response = result.stdout
        print("Response:", json.dumps(json.loads(response), indent=2))
        return json.loads(response)
    except Exception as e:
        print("Error:", str(e))
        return None

def test_all_endpoints():
    """Test all API endpoints"""
    
    # 1. Get configurations
    print("\n=== Testing Get Configurations ===")
    configs = run_curl("GET", "/configurations")
    
    # 2. Search available trips
    print("\n=== Testing Search Available Trips ===")
    tomorrow = (datetime.now() + timedelta(days=1)).strftime("%Y-%m-%dT00:00:00.000Z")
    search_data = {
        "boardingStationId": 1,
        "landingStationId": 6,
        "date": tomorrow,
        "departureDate": tomorrow,
        "returnDate": tomorrow,
        "passengerCount": 1,
        "isOneWay": True,
        "isReservation": False,
        "loginType": 2,
        "boardingStationName": "Dar Es Salaam",
        "landingStationName": "Morogoro"
    }
    trips = run_curl("POST", "/search/available/trips", search_data)
    
    if not trips or "trips" not in trips:
        print("No trips found or error in response")
        return
    
    # Get first trip for further testing
    trip = trips["trips"][0]
    trip_id = trip.get("tripTimeTableTrainSetId")
    
    # 3. Choose trip
    print("\n=== Testing Choose Trip ===")
    choose_trip_data = {"choice_trip": str(trip_id)}
    trip_choice = run_curl("POST", "/choose/trip", choose_trip_data)
    
    # 4. Choose railway
    print("\n=== Testing Choose Railway ===")
    railway_id = trip.get("railwayCars", [{}])[0].get("id")
    choose_railway_data = {"choose_railway": str(railway_id)}
    railway_choice = run_curl("POST", "/choose/railway", choose_railway_data)
    
    # 5. Request OTP
    print("\n=== Testing Request OTP ===")
    otp_data = {
        "isGuestUser": True,
        "phone": "657649154"  # Example phone number
    }
    otp_request = run_curl("POST", "/request/one/time/password", otp_data)
    
    if not otp_request or "key" not in otp_request:
        print("Failed to get OTP key")
        return
    
    # 6. Verify OTP (Note: This will fail without valid OTP)
    print("\n=== Testing Verify OTP ===")
    verify_data = {
        "key": otp_request["key"],
        "validationCode": "123456"  # Example OTP
    }
    otp_verify = run_curl("POST", "/verify/one/time/password", verify_data)
    
    # 7. Get available seats
    print("\n=== Testing Get Available Seats ===")
    seats_data = {
        "boardingStationId": 1,
        "landingStationId": 6,
        "tripTimeTableTrainSetId": trip_id
    }
    seats = run_curl("POST", "/get/available/seats", seats_data)
    
    # 8. Get ticket price
    print("\n=== Testing Get Ticket Price ===")
    price_data = {
        "boardingStationId": 1,
        "direction": 0,
        "landingStationId": 6,
        "routeId": 12,
        "ticketTypeId": 4
    }
    price = run_curl("POST", "/get/ticket/price", price_data)
    
    # 9. Create a ticket
    print("\n=== Testing Create Ticket ===")
    ticket_data = {
        "departure": {
            "boardingStationId": 1,
            "landingStationId": 6,
            "tripsTimeTableTrainsetId": trip_id,
            "accessKey": otp_request["key"],
            "bookingType": 0,
            "ticketTypeId": 4,
            "passengerName": "Test User",
            "railwayCarId": railway_id,
            "identityNo": "20000624111080000120",
            "phone": "657649154",
            "email": "test@example.com",
            "payerInformation": {
                "payerName": "Test Payer",
                "payerPhoneNumber": "657649154",
                "payerEmail": "test@example.com"
            }
        }
    }
    ticket = run_curl("POST", "/create/a/ticket", ticket_data)
    
    # 10. Get payment providers
    print("\n=== Testing Get Payment Providers ===")
    providers = run_curl("POST", "/get/active/payment/providers", {})
    
    # 11. Get push payment providers
    print("\n=== Testing Get Push Payment Providers ===")
    push_providers = run_curl("POST", "/get/push/payment/providers", {})
    
    # 12. Get ticket details
    print("\n=== Testing Get Ticket Details ===")
    ticket_details = run_curl("POST", "/get/ticket/details", {})

if __name__ == "__main__":
    test_all_endpoints() 