import json
import matplotlib.pyplot as pplt
import pandas as pd

def extract_pointcap_data(input_file_name, tick):
    with open('./dataset/'+input_file_name, 'r') as input_file:
        data = json.load(input_file)

        round_data = []
        for round in data['rounds']:
            pointcap_data = []
            for event in round['events']:
                if event.get('type') in ['pointcap','round_win'] :
                    pointcap_data.append(event)
            round_data.append(pointcap_data)

        raw_data = {}
        raw_data['time'] = {}
        raw_data['score'] = {}
        index = 0
        temp_pointcap_time = 0
        value = 0

        for round in round_data:
            value = 0
            raw_data['score'][index] = value
            raw_data['time'][index] = temp_pointcap_time
            index = index + 1
            for pointcap in round:
                if pointcap.get('type') == 'pointcap':
                    if pointcap['team'] == "Blue":
                        value = value - 1
                        if value == 0 : value = value - 1
                    elif pointcap['team'] == "Red":
                        value = value + 1
                        if value == 0 : value = value + 1
                elif pointcap.get('type') == 'round_win':
                    if pointcap['team'] == "Blue":
                        value = -3
                    elif pointcap['team'] == "Red":
                        value = 3

                raw_data['score'][index] = value
                raw_data['time'][index] = int(pointcap['time'] / 3 * 200)
                temp_pointcap_time = int(pointcap['time'] / 3 * 200)
                index = index + 1

        raw_data['score'][index] = value
        raw_data['time'][index] = temp_pointcap_time
        if temp_pointcap_time != int(data['info']['total_length'] / 3 * 200):
            raw_data['score'][index] = value
            raw_data['time'][index] = int(data['info']['total_length'] / 3 * 200)

        print(raw_data)
        print(str(data['info']['total_length']) + " = " + str(int(data['info']['total_length']) / 3 * 200))
    print(temp_pointcap_time)
    return raw_data

def calculate_target(raw_data) :
    buff_time = 0
    calculated_time = 0
    target_data = {}
    for index in raw_data['time']:
        time = raw_data['time'][index]
        value = raw_data['score'][index]

        if index == 0 or raw_data['score'][index - 1] - value > 2 or raw_data['score'][index - 1] - value < -2:
            pre_val = 0
        else:
            pre_val = raw_data['score'][index - 1]

        incr_dir = value-pre_val
        # incr_dir = -1 if pre_val > value else 1

        if time - buff_time == 0:
            incr = 0
        else:
            incr = incr_dir / (time - buff_time)
        value = pre_val

        for tick in range(buff_time, time):
            if tick % 200 % 11 == 0:
                target_data[f"{calculated_time}"] = value
                calculated_time = calculated_time + 1
            value = value + incr

        buff_time = time

    return target_data


def show(data):
    data_view = {}
    data_view['time'] = {}
    data_view['score'] = {}
    for entry in data:
        data_view['time'][entry] = entry
        data_view['score'][entry] = data[entry]

    data_view = json.dumps(data_view, indent=4)
    data_view = pd.read_json(data_view)

    fig = pplt.figure(figsize=(10, 3))
    ax = fig.add_subplot(111)

    scatter = ax.scatter(data_view.get(key='time'), data_view.get(key='score'), s=1)
    ax.set_xlabel("Time")
    ax.set_ylabel("Score")
    ax.set_title("View target : ")
    pplt.show()


# ---- Main -----
def main(input_file_name, tick):
    raw_data = extract_pointcap_data(input_file_name, tick)
    # show(calculate_target(raw_data))
    return calculate_target(raw_data)
