import os
import json
import time

import target
import clusters

folder_path_demo = "./parsed_demos/"
folder_path_logs = "./dataset/"
output_folder_path = "./targeted_demos/"
output_file = "output.json"


def main():
    compute_data()
    # combine_json_files()
    # lstm()
    print("done.")


def write_data(filename, target_data, clustered_data):
    with open(folder_path_demo+filename, 'r+') as file:
        data = json.load(file)
        print(str(len(data['Tick'])) + " : " + str(len(target_data)))
        for cluster in clustered_data:
            data.update(cluster)
        data.update({"target": target_data})
        file.seek(0)
        json.dump(data, open(output_folder_path+filename, 'w'), indent=4)
    print(str(len(clustered_data)) + " Clusters added")
    print("Target added")


def compute_data():
    validate_data = []
    buff_logs = []
    for filename_log in os.listdir(folder_path_logs):
        if filename_log.endswith(".json"):
            buff_logs.append(filename_log)

    for filename_demo in os.listdir(folder_path_demo):
        if filename_demo.endswith(".json"):
            if filename_demo in buff_logs:
                validate_data.append(filename_demo)

    for filename in validate_data:
        buff_time = time.perf_counter()
        print(os.path.splitext(filename)[0])

        (tick, clustered_data) = clusters.main(filename)
        target_data = target.main(filename, tick)

        write_data(filename, target_data, clustered_data)
        print("Wrote in " + str(round(time.perf_counter() - buff_time, 3)) + "s.\n")


# def combine_json_files():
#     combined_data = []
#
#     for filename in os.listdir(folder_path):
#         if filename.endswith(".json"):
#             file_path = os.path.join(folder_path, filename)
#
#             # Lire le contenu du fichier JSON
#             with open(file_path, "r") as file:
#                 json_data = json.load(file)
#
#                 # Ajouter les données à la liste combinée
#                 combined_data.append(json_data)
#
#                 # Ajouter une séparation entre les fichiers dans le fichier final
#                 combined_data.append({"separator": "##########"})
#
#     with open(output_file, "w") as outfile:
#         json.dump(combined_data, outfile, indent=4)

main()
