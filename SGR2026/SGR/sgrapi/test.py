import httpx
import asyncio
import os
import logging

logging.basicConfig(level=logging.DEBUG)

# Clear proxy environment variables if they exist
os.environ.pop("HTTP_PROXY", None)
os.environ.pop("HTTPS_PROXY", None)
os.environ.pop("ALL_PROXY", None)
os.environ.pop("NO_PROXY", None)

data = {
    "boardingStationId": 1,
    "landingStationId": 2,
    "date": "2024-07-25T00:00:00.000Z",
    "departureDate": "2024-07-25T00:00:00.000Z",
    "returnDate": "2024-07-25T00:00:00.000Z",
    "passengerCount": 1,
    "isOneWay": True,
    "isReservation": False,
    "loginType": 2,
    "boardingStationName": "Dar Es Salaam",
    "landingStationName": "Pugu",
}

headers = {
    "Content-Md5": "c353ba9aa1ae612b6527bf8663016d8d",
    "Customheaderparam": "197.250.198.0",
    "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
}


async def main():
    async with httpx.AsyncClient(proxies=None, verify=False) as client:
        response = await client.post(
            "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/Public/SearchTrip",
            headers=headers,
            json=data,
            timeout=60,
        )

        if response.status_code == 200:
            print(response.text)
        else:
            print(response.content)


import asyncio

asyncio.run(main())
