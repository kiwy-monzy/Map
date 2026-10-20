import os
import httpx
from io import BytesIO
from dotenv import load_dotenv
from PIL import Image, ImageDraw, ImageFont
import numpy as np

load_dotenv()

S3_URL = os.getenv("S3_API_URL", "")


def process_seating_data(data):
    row_count = data["rowCount"]

    # Identify valid columns and their descriptions
    valid_columns = {}
    for seat in data["seats"]:
        col = seat["column"] - 1
        description = seat["columnDescription"]
        if description and description not in valid_columns.values():
            valid_columns[col] = description

    # Sort valid columns based on original order
    valid_columns = dict(sorted(valid_columns.items(), reverse=False))
    valid_keys = list(reversed(valid_columns.keys()))
    print(valid_columns)

    # Initialize seats and occupied arrays with adjusted column count
    adjusted_column_count = len(valid_columns)
    seats = np.zeros((row_count, adjusted_column_count), dtype=int)
    occupied = np.zeros((row_count, adjusted_column_count), dtype=bool)

    for seat in data["seats"]:
        col = seat["column"] - 1
        if col in valid_columns:
            row = seat["row"] - 1  # Adjust for zero-based indexing
            adj_col = valid_keys.index(col)  # Adjust column index
            seats[row, adj_col] = 1
            occupied[row, adj_col] = not seat["isAvailable"]

    column_descriptions = list(valid_columns.values())
    return seats, occupied, row_count, adjusted_column_count, column_descriptions


def create_seat_map_image(
    rows,
    cols,
    seats,
    occupied,
    column_descriptions,
    seat_image_path,
    seat_size=60,
    margin=20,
):
    # Load and resize seat images for available and occupied seats
    seat_image_available = Image.open(seat_image_path.get("available")).resize(
        (seat_size, seat_size)
    )
    seat_image_occupied = Image.open(seat_image_path.get("occupied")).resize(
        (seat_size, seat_size)
    )

    img_width = cols * seat_size + (cols + 3) * margin
    img_height = rows * seat_size + (rows + 3) * margin

    # Create a blank image with white background
    img = Image.new("RGB", (img_width, img_height), color="white")
    draw = ImageDraw.Draw(img)

    font = ImageFont.load_default()

    # Draw row labels (1 to rows)
    for row in range(rows):
        label = str(row + 1)
        label_position = (
            margin // 2,
            (row + 1) * (seat_size + margin) + margin + seat_size // 4,
        )
        draw.text(label_position, label, fill="black", font=font)

    # Draw column labels (A to last valid column) from right to left
    for col, desc in enumerate(reversed(column_descriptions)):
        label = desc
        label_position = (
            (col + 1) * (seat_size + margin) + seat_size // 4,
            margin // 2,
        )
        draw.text(label_position, label, fill="black", font=font)

    # Draw seats with labels
    for row in range(rows):
        for col in range(cols):
            top_left = (
                col * seat_size + (col + 1) * margin + margin,
                row * seat_size + (row + 1) * margin + margin,
            )
            seat_label = f"{column_descriptions[-col-1]}{row + 1}"
            if seats[row, col] == 1:
                # Use appropriate seat image based on occupancy
                seat_to_draw = (
                    seat_image_occupied if occupied[row, col] else seat_image_available
                )
                # Draw white rectangle as background for the seat
                draw.rectangle(
                    [top_left, (top_left[0] + seat_size, top_left[1] + seat_size)],
                    fill="white",
                )
                img.paste(seat_to_draw, top_left, seat_to_draw)
                text_position = (
                    top_left[0] + seat_size // 3 + 2,
                    top_left[1] + seat_size // 4,
                )
                draw.text(text_position, seat_label, fill="black", font=font)

    return img


def upload_file_to_s3(image_file, filename):
    """
    Upload a file to an S3 bucket.

    Args:
        image_file (PIL.Image): The Pillow image object to be uploaded.
        filename (str): The name of the file to be uploaded.

    Returns:
        str: The URL of the uploaded file.
    """
    try:
        # Convert Pillow image to bytes
        with BytesIO() as image_bytes:
            image_file.save(image_bytes, format="JPEG")
            image_bytes.seek(0)

            # Post the image data to S3
            response = httpx.post(
                S3_URL,
                data=image_bytes,
                headers={
                    "Content-Type": "image/jpeg",
                    "File-Name": filename,
                },
                timeout=30,
            )

            # Check if upload was successful
            if response.status_code == 200:
                return response.json().get("body", {}).get("url", "")
            else:
                print(f"Upload failed with status code {response.status_code}")
                return ""

    except Exception as e:
        print(f"Exception occurred: {e}")
        return ""


def seatmap_to_url(seat_map_data):

    seats, occupied, row_count, column_count, column_descriptions = process_seating_data(
        seat_map_data
    )

    seat_image_path = {"available": "seat-available.png", "occupied": "seat-occupied.png"}
    seat_map_image = create_seat_map_image(
        row_count, column_count, seats, occupied, column_descriptions, seat_image_path
    )
    print("Seat map image created")
    return upload_file_to_s3(seat_map_image, "seat_map")

