import re

import secrets
import json
import random
import phonenumbers
from logger import logger
from datetime import datetime
from phonenumbers import carrier


class Utilities(object):
    @staticmethod
    async def get_mno_provider(phone_number: str, country='TZ')-> str:
        print("Getting MNO provider")
        phone_number = phonenumbers.parse(phone_number, country)
        carrier_name = carrier.name_for_number(phone_number, "en").upper()
        return carrier_name

    @staticmethod
    async def convert_date_to_words(date_str):
        """
        Convert a date string from 'yyyy-mm-dd' format to a worded format 'Month day, year'
        using only datetime module.

        Args:
        date_str (str): A date string in 'yyyy-mm-dd' format.

        Returns:
        str: The date string in 'Month day, year' format.
        """
        # Parse the date string into a datetime object
        date_obj = datetime.strptime(date_str, "%Y-%m-%d")

        # Format the date string
        date_in_words = date_obj.strftime("%B %d, %Y")

        return date_in_words

    @staticmethod
    async def date_to_iso(date_str: str):
        # Regex pattern for different date formats (with optional zero-padding on day and month)
        date_pattern = re.compile(
            r"\b(\d{4})[-/](\d{1,2})[-/](\d{1,2})\b|\b(\d{1,2})[-/](\d{1,2})[-/](\d{4})\b|\b(\d{1,2})[.](\d{1,2})[.](\d{4})\b"
        )
        match = date_pattern.match(date_str)

        # If there is no match, return the current date in ISO format
        if not match:
            logger.info("Invalid date format, returning current date")
            return datetime.now().isoformat()

        # Determine which pattern matched and extract the date components
        if match.group(1):
            # Format is YYYY/MM/DD or YYYY-MM-DD
            year, month, day = match.group(1), match.group(2), match.group(3)
        elif match.group(7):
            # Format is DD.MM.YYYY
            day, month, year = match.group(7), match.group(8), match.group(9)
        else:
            # Format is DD/MM/YYYY, DD-MM-YYYY, MM/DD/YYYY, or MM-DD-YYYY
            day, month, year = match.group(4), match.group(5), match.group(6)

        # Creating a date object from the parsed date components
        date_obj = datetime(year=int(year), month=int(month), day=int(day))

        # Check if date_obj is less than today's date and adjust if necessary
        current_date = datetime.now().date()
        if date_obj.date() < current_date:
            date_obj = current_date

        # Convert to ISO format
        return date_obj.isoformat()

    @staticmethod
    def build_menu(body: str, button: str, title: str, rows: list):
        return {
            "send_button": {
                "body": body,
                "action": {
                    "button": button,
                    "sections": [
                        {
                            "title": title,
                            "rows": rows,
                        }
                    ],
                },
            }
        }

    @staticmethod
    def generate_random_header():
        user_agents = {
        "Windows": [
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36",
            "Mozilla/5.0 (Windows NT 6.1; WOW64; Trident/7.0; AS; rv:11.0) like Gecko",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:89.0) Gecko/20100101 Firefox/89.0",
            "Mozilla/5.0 (Windows NT 10.0; WOW64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/54.0.2840.99 Safari/537.36",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:115.0) Gecko/20100101 Firefox/115.0",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Edg/120.0.2210.91",
        ],
        "macOS": [
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/14.0.3 Safari/605.1.15",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_14_6) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/85.0.4183.102 Safari/537.36",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_11_6) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/53.0.2785.143 Safari/537.36",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14.1; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14.1; rv:115.0) Gecko/20100101 Firefox/115.0",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_1) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Safari/605.1.15",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Edg/120.0.2210.91",
        ],
        "Linux": [
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36",
            "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:78.0) Gecko/20100101 Firefox/78.0",
            "Mozilla/5.0 (X11; Linux i686; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (X11; Linux x86_64; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (X11; Ubuntu; Linux i686; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (X11; Fedora; Linux x86_64; rv:109.0) Gecko/20100101 Firefox/121.0",
            "Mozilla/5.0 (Linux x86_64; rv:115.0) Gecko/20100101 Firefox/115.0",
        ],
        "Android": [
            "Mozilla/5.0 (Linux; Android 10; Pixel 3 XL) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android 9; SM-G960U) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.101 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android 8.0.0; Nexus 6P Build/OPR6.170623.017) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/62.0.3202.94 Mobile Safari/537.36",
        ],
        "iOS": [
            "Mozilla/5.0 (iPhone; CPU iPhone OS 14_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/14.0 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (iPad; CPU OS 14_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/14.0 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 13_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/13.1.1 Mobile/15E148 Safari/604.1",
        ],
    }
    
        platform = random.choice(list(user_agents.keys()))
        user_agent = random.choice(user_agents[platform])
        return {
            "Accept": "application/json, text/plain, */*",
            "Accept-Encoding": "gzip, deflate, br, zstd",
            "Accept-Language": "en-US",
            "Access-Control-Allow-Origin": "*",
            "Connection": "keep-alive",
            "Content-Type": "application/json",
            "Host": "sgrticket-api.trc.co.tz",
            "Origin": "https://sgrticket.trc.co.tz",
            "Referer": "https://sgrticket.trc.co.tz/",
            "Sec-Ch-Ua": '"Not/A)Brand";v="8", "Chromium";v="126", "Brave";v="126"',
            "Sec-Ch-Ua-Mobile": "?1",
            "Sec-Ch-Ua-Platform": f'"{platform}"',
            "Sec-Fetch-Dest": "empty",
            "Sec-Fetch-Mode": "cors",
            "Sec-Fetch-Site": "same-site",
            "Sec-Gpc": "1",
            "User-Agent": user_agent,
        }
