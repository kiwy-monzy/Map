# SGR API Curl Commands

## Common Headers
All requests should include these headers:
```
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d"
```

## 1. Get Configurations
```bash
curl -X GET "http://localhost:8000/configurations" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d"
```

## 2. Search Available Trips
```bash
curl -X POST "http://localhost:8000/search/available/trips" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "boardingStationId": 1,
    "landingStationId": 6,
    "date": "2024-03-20T00:00:00.000Z",
    "departureDate": "2024-03-20T00:00:00.000Z",
    "returnDate": "2024-03-20T00:00:00.000Z",
    "passengerCount": 1,
    "isOneWay": true,
    "isReservation": false,
    "loginType": 2,
    "boardingStationName": "Dar Es Salaam",
    "landingStationName": "Morogoro"
}'
```

## 3. Choose Trip
```bash
curl -X POST "http://localhost:8000/choose/trip" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "choice_trip": "1755"
}'
```

## 4. Choose Railway
```bash
curl -X POST "http://localhost:8000/choose/railway" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "choose_railway": "204"
}'
```

## 5. Request OTP
```bash
curl -X POST "http://localhost:8000/request/one/time/password" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "isGuestUser": true,
    "phone": "657649154"
}'
```

## 6. Verify OTP
```bash
curl -X POST "http://localhost:8000/verify/one/time/password" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "key": "7991e043-a0bb-44d3-8022-94e1732a47c2",
    "validationCode": "123456"
}'
```

## 7. Get Available Seats
```bash
curl -X POST "http://localhost:8000/get/available/seats" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "boardingStationId": 1,
    "landingStationId": 6,
    "tripTimeTableTrainSetId": 1755
}'
```

## 8. Get Ticket Price
```bash
curl -X POST "http://localhost:8000/get/ticket/price" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "boardingStationId": 1,
    "direction": 0,
    "landingStationId": 6,
    "routeId": 12,
    "ticketTypeId": 4
}'
```

## 9. Create Ticket
```bash
curl -X POST "http://localhost:8000/create/a/ticket" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{
    "departure": {
        "boardingStationId": 1,
        "landingStationId": 6,
        "tripsTimeTableTrainsetId": 1755,
        "accessKey": "7991e043-a0bb-44d3-8022-94e1732a47c2",
        "bookingType": 0,
        "ticketTypeId": 4,
        "passengerName": "Test User",
        "railwayCarId": 204,
        "identityNo": "20000624111080000120",
        "phone": "657649154",
        "email": "test@example.com",
        "payerInformation": {
            "payerName": "Test Payer",
            "payerPhoneNumber": "657649154",
            "payerEmail": "test@example.com"
        }
    }
}'
```

## 10. Get Active Payment Providers
```bash
curl -X POST "http://localhost:8000/get/active/payment/providers" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{}'
```

## 11. Get Push Payment Providers
```bash
curl -X POST "http://localhost:8000/get/push/payment/providers" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{}'
```

## 12. Get Ticket Details
```bash
curl -X POST "http://localhost:8000/get/ticket/details" \
-H "Content-Type: application/json" \
-H "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36" \
-H "CustomHeaderParam: 197.250.198.0" \
-H "Content-MD5: c353ba9aa1ae612b6527bf8663016d8d" \
-d '{}'
```

## Notes:
1. Replace `http://localhost:8000` with your actual API server URL if different
2. Update dates in the requests to use current/future dates
3. The OTP key and validation code should be replaced with actual values
4. IDs (trip, railway, etc.) should be replaced with actual values from your system 